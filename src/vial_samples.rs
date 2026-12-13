use crate::{layout::Layout, tester::Tester};
use serde_json::Value;

pub fn definition(id: &str) -> Value {
    let path = format!("{}/examples/vial/{id}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn verify(json: &Value, bits: u32, expected: usize) -> Layout {
    let layout = Layout::parse(json, bits).unwrap();
    let mut t = Tester::new(&layout);
    assert_eq!(layout.keys.len(), expected, "options {bits}");
    assert_eq!(
        t.progress(),
        (0, expected),
        "duplicate switch, options {bits}"
    );
    let mut rows = vec![0; layout.rows];
    t.sample(&rows);
    for (i, key) in layout.keys.iter().enumerate() {
        let (row, col) = key.switch;
        rows[row] = 1 << col;
        t.sample(&rows);
        assert_eq!(t.status(key.switch), (true, false));
        rows[row] = 0;
        t.sample(&rows);
        assert_eq!(t.progress(), (i + 1, expected));
    }
    layout
}

#[test]
fn split_boards_and_keychron() {
    for (id, count) in [("corne", 42), ("ergodox", 76), ("q6-iso", 110), ("q0", 21)] {
        let board = verify(&definition(id), 0, count);
        println!("{id}  {count} switches  {:?}", board.size);
        if id == "q6-iso" {
            assert_eq!(board.keys.iter().filter(|k| k.rects.len() == 2).count(), 1);
        }
        if id == "q0" {
            assert_eq!(board.size, (4., 6.));
        }
    }
}

#[test]
fn alice_and_planck_all_options() {
    let alice = definition("alice");
    let planck = definition("planck");
    for bits in 0..8 {
        let a = verify(
            &alice,
            bits,
            65 + (bits >> 2) as usize - ((bits >> 1) & 1) as usize,
        );
        let p = verify(&planck, bits, [47, 48, 46, 44][(bits >> 1) as usize]);
        println!("options {bits}: alice {:?}, planck {:?}", a.size, p.size);
        assert_eq!(p.size, (12., 4.));
    }
}

#[test]
fn dz60_all_options() {
    let json = definition("dz60");
    for split in 0..2 {
        for iso in 0..2 {
            for (row, nrow) in [12, 13, 13, 13, 14, 14, 13, 14, 14, 15]
                .into_iter()
                .enumerate()
            {
                for (bottom, nbot) in [8, 7, 9, 9, 8, 10, 11].into_iter().enumerate() {
                    let bits = (split << 8) | (iso << 7) | (row << 3) | bottom;
                    let board = verify(&json, bits as u32, 41 + split + nrow + nbot);
                    assert_eq!(board.size, (15., 5.), "options {bits}");
                    assert_eq!(
                        board.keys.iter().filter(|k| k.rects.len() == 2).count(),
                        iso
                    );
                }
            }
        }
    }
}
