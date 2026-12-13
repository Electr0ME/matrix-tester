use crate::{
    layout::{Layout, Switch},
    vial::{Matrix, Session, Transport},
};
use anyhow::Result;
use async_channel::Sender;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::{
    ffi::CString,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

pub enum Command {
    Next,
    Unlock,
    Active(bool),
    Quit,
}
pub enum Event {
    List(usize, usize),
    Waiting,
    Ready(Layout, Vec<Switch>),
    Unlocking(u8),
    Unlocked,
    Sample(Matrix),
    ReleasesOnly(Matrix),
    Error(String),
}

fn devices(api: &mut HidApi) -> Result<Vec<DeviceInfo>> {
    api.refresh_devices()?;
    let mut list: Vec<_> = api
        .device_list()
        .filter(|d| {
            d.usage_page() == 0xff60
                && d.usage() == 0x61
                && d.serial_number()
                    .is_some_and(|s| s.to_ascii_lowercase().contains("vial:f64c2b3c"))
        })
        .cloned()
        .collect();
    list.sort_by(|a, b| a.path().cmp(b.path()));
    Ok(list)
}

// A system shortcut can take focus before the next USB report. Only bits
// already down at that point may survive, and only for this short interval.
struct ReleaseWatch {
    held: Matrix,
    until: Instant,
}

impl ReleaseWatch {
    fn start(held: Matrix, now: Instant) -> Option<Self> {
        held.iter().any(|&bits| bits != 0).then_some(Self {
            held,
            until: now + Duration::from_millis(500),
        })
    }

    fn pending(&self, now: Instant) -> bool {
        now < self.until && self.held.iter().any(|&bits| bits != 0)
    }

    fn update(&mut self, sample: &[u32]) -> Option<Matrix> {
        let mut changed = false;
        for (held, current) in self.held.iter_mut().zip(sample) {
            changed |= *held & !current != 0;
            *held &= current;
        }
        changed.then(|| self.held.clone())
    }
}

struct Live {
    session: Session<HidDevice>,
    last: Option<Matrix>,
    releases: Option<ReleaseWatch>,
    poll_at: Instant,
    status_at: Instant,
    remaining: Option<u8>,
    resume_unlock: bool,
}

impl Live {
    fn open(api: &HidApi, info: &DeviceInfo, events: &Sender<Event>) -> Result<Self> {
        let session = Session::connect(info.open_device(api)?)?;
        let combo = if session.locked {
            session.combo.clone()
        } else {
            vec![]
        };
        anyhow::ensure!(
            !session.locked || !combo.is_empty(),
            "Missing unlock combination"
        );
        events.try_send(Event::Ready(session.layout.clone(), combo))?;
        let resume_unlock = session.unlocking;
        Ok(Self {
            session,
            last: None,
            releases: None,
            poll_at: Instant::now(),
            status_at: Instant::now() + Duration::from_secs(1),
            remaining: None,
            resume_unlock,
        })
    }

    fn focus_changed(&mut self, active: bool) {
        let last = self.last.take();
        self.releases = if active {
            None
        } else {
            last.and_then(|held| ReleaseWatch::start(held, Instant::now()))
        };
    }

    fn poll(&mut self, active: bool, events: &Sender<Event>) -> Result<bool> {
        let now = Instant::now();
        if now < self.poll_at {
            return Ok(false);
        }
        if !active {
            if let Some(watch) = &mut self.releases {
                if watch.pending(now) {
                    self.poll_at = now + Duration::from_millis(16);
                    if let Some(held) = watch.update(&self.session.matrix()?) {
                        events.try_send(Event::ReleasesOnly(held))?;
                    }
                }
                if !watch.pending(now) {
                    self.releases = None;
                }
            }
            return Ok(false);
        }
        if self.session.locked {
            self.poll_at = now + Duration::from_millis(110);
            if self.session.unlocking {
                let left = self.session.poll_unlock()?;
                if !self.session.locked {
                    // A pre-existing unlock prevented reading layout options on connect.
                    if self.resume_unlock {
                        return Ok(true);
                    }
                    events.try_send(Event::Unlocked)?;
                } else if self.remaining != Some(left) {
                    events.try_send(Event::Unlocking(left))?;
                    self.remaining = Some(left);
                }
            } else if now >= self.status_at {
                self.status_at = now + Duration::from_secs(1);
                if self.session.device.request(&[0xfe, 5])?[0] == 1 {
                    return Ok(true);
                }
            }
        } else {
            self.poll_at = now + Duration::from_millis(5);
            if now >= self.status_at {
                self.status_at = now + Duration::from_secs(1);
                if self.session.device.request(&[0xfe, 5])?[0] != 1 {
                    return Ok(true);
                }
            }
            let sample = self.session.matrix()?;
            if self.last.as_ref() != Some(&sample) {
                events.try_send(Event::Sample(sample.clone()))?;
                self.last = Some(sample);
            }
        }
        Ok(false)
    }
}

pub fn run(rx: Receiver<Command>, events: Sender<Event>) {
    // Keep USB enumeration off the matrix polling thread.
    let (tx, lists) = mpsc::channel();
    thread::spawn(move || {
        let mut api = None;
        let mut previous = None;
        loop {
            let result = (|| -> Result<_> {
                if api.is_none() {
                    api = Some(HidApi::new()?);
                }
                devices(api.as_mut().unwrap())
            })();
            let paths = result
                .as_ref()
                .ok()
                .map(|v| v.iter().map(|d| d.path().to_owned()).collect::<Vec<_>>());
            if previous.as_ref() != Some(&paths) {
                if tx.send(result).is_err() {
                    break;
                }
                previous = Some(paths);
            }
            thread::sleep(Duration::from_millis(900));
        }
    });
    let mut list: Vec<DeviceInfo> = vec![];
    let mut selected: Option<CString> = None;
    let mut live: Option<Live> = None;
    let mut active = false;
    let mut retry = Instant::now();
    let mut error = String::new();
    while !events.is_closed() {
        let wait = if let Some(l) = &live
            && (active || l.releases.is_some())
        {
            l.poll_at
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(50))
        } else {
            Duration::from_millis(50)
        };
        let cmd = match rx.recv_timeout(wait) {
            Ok(Command::Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            c => c.ok(),
        };
        let step = (|| -> Result<()> {
            let mut changed = false;
            if let Ok(result) = lists.try_recv() {
                list = result?;
                changed = true;
            }
            let pos = list
                .iter()
                .position(|i| Some(i.path()) == selected.as_deref());
            let mut index = pos.unwrap_or(0);
            match cmd {
                Some(Command::Next) if list.len() > 1 => {
                    index = (index + 1) % list.len();
                    changed = true;
                }
                Some(Command::Active(value)) if value != active => {
                    active = value;
                    if let Some(l) = &mut live {
                        l.focus_changed(value);
                    }
                }
                Some(Command::Unlock) => {
                    if let Some(l) = &mut live {
                        l.session.start_unlock()?;
                    }
                }
                _ => {}
            }
            if changed {
                if pos != Some(index) || list.is_empty() {
                    live = None;
                    selected = list.get(index).map(|d| d.path().to_owned());
                    retry = Instant::now();
                    error.clear();
                    events.try_send(Event::Waiting)?;
                }
                events.try_send(Event::List(index, list.len()))?;
            }
            if live.is_none() && !list.is_empty() && Instant::now() >= retry {
                live = Some(Live::open(&HidApi::new()?, &list[index], &events)?);
                error.clear();
            }
            if let Some(l) = &mut live
                && l.poll(active, &events)?
            {
                live = None;
            }
            Ok(())
        })();
        if let Err(e) = step {
            live = None;
            retry = Instant::now() + Duration::from_secs(2);
            if error != e.to_string() {
                error = e.to_string();
                let _ = events.try_send(Event::Error(error.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_watch_only_reports_releases_and_stops_when_done() {
        let now = Instant::now();
        assert!(ReleaseWatch::start(vec![0, 0], now).is_none());
        let mut watch = ReleaseWatch::start(vec![1, 4], now).unwrap();
        assert_eq!(watch.update(&[3, 4]), None);
        assert_eq!(watch.update(&[2, 4]), Some(vec![0, 4]));
        assert_eq!(watch.update(&[3, 4]), None);
        assert_eq!(watch.update(&[3, 0]), Some(vec![0, 0]));
        assert!(!watch.pending(now));
    }

    #[test]
    fn held_key_does_not_keep_polling_in_background() {
        let now = Instant::now();
        let watch = ReleaseWatch::start(vec![1], now).unwrap();
        assert!(watch.pending(now));
        assert!(!watch.pending(now + Duration::from_millis(500)));
    }
}
