use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::HashMap;

pub type Switch = (usize, usize);
type Point = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug)]
pub struct Key {
    pub switch: Switch,
    pub rects: Vec<Rect>,
    origin: Point,
    rotation: f32,
    offset: Point,
}

impl Key {
    pub fn transform(&self, x: f32, y: f32) -> Point {
        let (s, c) = self.rotation.sin_cos();
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        (
            self.origin.0 + dx * c - dy * s + self.offset.0,
            self.origin.1 + dx * s + dy * c + self.offset.1,
        )
    }

    fn corners(&self) -> impl Iterator<Item = Point> + '_ {
        self.rects
            .iter()
            .flat_map(|r| {
                [
                    (r.x, r.y),
                    (r.x + r.w, r.y),
                    (r.x, r.y + r.h),
                    (r.x + r.w, r.y + r.h),
                ]
            })
            .map(|(x, y)| self.transform(x, y))
    }
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub name: String,
    pub rows: usize,
    pub cols: usize,
    pub keys: Vec<Key>,
    pub size: Point,
}

fn pair(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn options(labels: &Value, mut bits: u32) -> Result<Vec<usize>> {
    let labels = labels.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut choices = vec![0; labels.len()];
    let mut used = 0;
    for (i, label) in labels.iter().enumerate().rev() {
        let count = if label.is_string() {
            2
        } else {
            label
                .as_array()
                .context("Invalid layout label")?
                .len()
                .saturating_sub(1)
        };
        ensure!(count >= 2, "Missing layout choices");
        let width = (count - 1).ilog2() + 1;
        used += width;
        ensure!(used <= 32, "Too many layout choices");
        let value = bits as usize & ((1usize << width) - 1);
        ensure!(value < count, "Invalid saved layout choice");
        choices[i] = value;
        bits >>= width;
    }
    Ok(choices)
}

fn number(v: &Value, name: &str, default: f32) -> Result<f32> {
    let Some(field) = v.get(name) else {
        return Ok(default);
    };
    let n = field.as_f64().context("Invalid KLE number")? as f32;
    ensure!(n.abs() <= 4096., "Invalid layout geometry");
    Ok(n)
}

fn min_point(a: Point, b: Point) -> Point {
    (a.0.min(b.0), a.1.min(b.1))
}

impl Layout {
    pub fn parse(json: &Value, bits: u32) -> Result<Self> {
        let rows = json["matrix"]["rows"].as_u64().context("Missing rows")? as usize;
        let cols = json["matrix"]["cols"].as_u64().context("Missing columns")? as usize;
        ensure!(
            (1..=32).contains(&cols) && (1..=255).contains(&rows),
            "Invalid matrix size"
        );
        let choices = options(&json["layouts"]["labels"], bits)?;
        let lines = json["layouts"]["keymap"]
            .as_array()
            .context("Missing keymap")?;
        let mut all = Vec::new();
        let mut anchors = HashMap::new();
        let (mut x, mut y) = (0., 0.);
        let mut origin = (0., 0.);
        let mut angle = 0.;
        let (mut w, mut h) = (1., 1.);
        let (mut x2, mut y2, mut w2, mut h2) = (0., 0., 0., 0.);
        let mut decal = false;
        let mut stepped = false;
        for (i, line) in lines.iter().enumerate() {
            if i == 0 && line.is_object() {
                continue;
            }
            for item in line.as_array().context("Invalid KLE row")? {
                if item.is_object() {
                    angle = number(item, "r", angle)?;
                    if item.get("rx").is_some() || item.get("ry").is_some() {
                        origin = (number(item, "rx", origin.0)?, number(item, "ry", origin.1)?);
                        (x, y) = origin;
                    }
                    x += number(item, "x", 0.)?;
                    y += number(item, "y", 0.)?;
                    w = number(item, "w", w)?;
                    h = number(item, "h", h)?;
                    x2 = number(item, "x2", x2)?;
                    y2 = number(item, "y2", y2)?;
                    w2 = number(item, "w2", w2)?;
                    h2 = number(item, "h2", h2)?;
                    decal = item["d"].as_bool().unwrap_or(decal);
                    stepped = item["l"].as_bool().unwrap_or(stepped);
                    continue;
                }
                let label = item.as_str().context("Invalid KLE label")?;
                let mut fields = label.split('\n');
                let switch = pair(fields.next().unwrap_or(""));
                let option = fields.nth(2).and_then(pair);
                // Encoder directions and decals occupy KLE space but aren't switches.
                let encoder = label.lines().any(|s| s.trim() == "e");
                if !decal
                    && !encoder
                    && let Some(switch) = switch
                {
                    ensure!(w > 0. && h > 0. && w2 >= 0. && h2 >= 0., "Invalid key size");
                    let mut rects = vec![Rect { x, y, w, h }];
                    if x2 != 0. || y2 != 0. || (w2 != 0. && w2 != w) || (h2 != 0. && h2 != h) {
                        let second = Rect {
                            x: x + x2,
                            y: y + y2,
                            w: if w2 > 0. { w2 } else { w },
                            h: if h2 > 0. { h2 } else { h },
                        };
                        if stepped {
                            // Flatten stepped caps to their full footprint. KLE still
                            // advances the cursor by the original primary width.
                            let left = x.min(second.x);
                            let top = y.min(second.y);
                            rects[0] = Rect {
                                x: left,
                                y: top,
                                w: (x + w).max(second.x + second.w) - left,
                                h: (y + h).max(second.y + second.h) - top,
                            };
                        } else {
                            rects.push(second);
                        }
                    }
                    let key = Key {
                        switch,
                        rects,
                        origin,
                        rotation: angle.to_radians(),
                        offset: (0., 0.),
                    };
                    if let Some(group) = option {
                        let start = key.corners().fold((f32::MAX, f32::MAX), min_point);
                        anchors
                            .entry(group)
                            .and_modify(|p| *p = min_point(*p, start))
                            .or_insert(start);
                    }
                    all.push((key, option));
                }
                x += w;
                (w, h) = (1., 1.);
                (x2, y2, w2, h2) = (0., 0., 0., 0.);
                decal = false;
                stepped = false;
            }
            x = origin.0;
            y += 1.;
        }
        let mut keys = Vec::new();
        for (mut key, option) in all {
            if let Some((idx, opt)) = option {
                if choices.get(idx).copied().unwrap_or(0) != opt {
                    continue;
                }
                let base = anchors
                    .get(&(idx, 0))
                    .context("Missing default layout group")?;
                let p = anchors[&(idx, opt)];
                key.offset = (base.0 - p.0, base.1 - p.1);
            }
            ensure!(
                key.switch.0 < rows && key.switch.1 < cols,
                "Key outside matrix"
            );
            keys.push(key);
        }
        ensure!(!keys.is_empty(), "No switches in layout");
        let min = keys
            .iter()
            .flat_map(Key::corners)
            .fold((f32::MAX, f32::MAX), min_point);
        let mut size: Point = (0., 0.);
        for k in &mut keys {
            k.offset.0 -= min.0;
            k.offset.1 -= min.1;
            for (x, y) in k.corners() {
                size = (size.0.max(x), size.1.max(y));
            }
        }
        ensure!(size.0 > 0. && size.1 > 0., "Empty keyboard geometry");
        let name = json["name"].as_str().unwrap_or("Vial keyboard").to_owned();
        Ok(Self {
            name,
            rows,
            cols,
            keys,
            size,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn split_space_replaces_default_and_aligns() {
        let json = json!({"matrix":{"rows":2,"cols":4},"layouts":{
            "labels":["Split",["Position","A","B","C"]],
            "keymap":[["0,0",{"w":2},"0,1\n\n\n0,0","0,3"],
                      ["1,0\n\n\n0,1","1,1\n\n\n0,1"]]}});
        assert_eq!(options(&json["layouts"]["labels"], 6).unwrap(), [1, 2]);
        let single = Layout::parse(&json, 0).unwrap();
        let split = Layout::parse(&json, 4).unwrap();
        assert_eq!(single.size, (4., 1.));
        assert_eq!(split.size, single.size);
        assert_eq!(split.keys.len(), 4);
        assert_eq!(split.keys[2].corners().next(), Some((1., 0.)));
    }

    #[test]
    fn iso_and_stepped_caps_preserve_spacing_and_switch_count() {
        let json = serde_json::from_str(include_str!("../examples/iso-stepped.json")).unwrap();
        let layout = Layout::parse(&json, 0).unwrap();
        assert_eq!(layout.size, (15., 5.));
        assert_eq!(layout.keys.len(), 62);
        let find = |pos| layout.keys.iter().find(|k| k.switch == pos).unwrap();
        let caps = find((2, 0));
        assert_eq!(caps.rects.len(), 1);
        let cap = caps.rects[0];
        assert_eq!((cap.x, cap.y, cap.w, cap.h), (0., 2., 1.75, 1.));
        assert_eq!(cap.x + cap.w, find((2, 1)).rects[0].x);
        let enter = find((2, 13));
        assert_eq!(enter.rects.len(), 2);
        let top = enter.rects[1];
        assert_eq!((top.x, top.y, top.w, top.h), (13.5, 1., 1.5, 1.));
        assert_eq!(enter.rects[0].x, 13.75);
        let mut tester = crate::tester::Tester::new(&layout);
        tester.sample(&[0; 5]);
        tester.sample(&[0, 0, 1 | (1 << 13), 0, 0]);
        tester.sample(&[0; 5]);
        assert_eq!(tester.progress(), (2, 62));
    }

    #[test]
    fn iso_rotation_and_ignored_encoders() {
        let json = json!({"matrix":{"rows":1,"cols":2},"layouts":{"keymap":[
            [{"r":90,"rx":8,"ry":3,"w":1.25,"h":2,"x2":-0.25,"w2":1.5,"h2":1},"0,0",
              "0,1\n\n\n\n\n\n\n\n\ne",{"d":true},"0,1"]]}});
        let layout = Layout::parse(&json, 0).unwrap();
        assert_eq!(layout.keys.len(), 1);
        assert_eq!(layout.keys[0].rects.len(), 2);
        assert!((layout.size.0 - 2.).abs() < 0.001 && (layout.size.1 - 1.5).abs() < 0.001);
    }
}
