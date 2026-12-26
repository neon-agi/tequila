use super::*;

fn keyed(identity: u64) -> Key {
    Key {
        identity,
        ..Key::default()
    }
}

#[test]
fn range_overlap_detects_touching_and_disjoint_spans() {
    let a = Range { address: 0x100, bytes: 0x40 };
    let b = Range { address: 0x13F, bytes: 0x10 };
    let c = Range { address: 0x140, bytes: 0x10 };
    assert!(a.overlaps(&b));
    assert!(b.overlaps(&a));
    assert!(!a.overlaps(&c));
    assert!(!c.overlaps(&a));
}

#[test]
fn least_recently_used_model_makes_room() {
    let mut models = Models::new();
    for id in 0..MODELS as u64 {
        models.add(keyed(id), Stage::Refused(Outcome::UnrecognisedProgram));
    }
    // Touch model 0 so model 1 becomes oldest.
    assert!(matches!(models.find(&keyed(0)), Found::Left(Outcome::UnrecognisedProgram)));
    models.add(keyed(100), Stage::Refused(Outcome::UnrecognisedProgram));
    assert!(matches!(models.find(&keyed(0)), Found::Left(Outcome::UnrecognisedProgram)));
    assert!(matches!(models.find(&keyed(1)), Found::Unknown));
    assert!(matches!(models.find(&keyed(100)), Found::Left(Outcome::UnrecognisedProgram)));
}

#[test]
fn tables_of_rejects_oversized_or_unaligned_tables() {
    let network = plan::Network {
        small: 4,
        gathered: 4,
        outputs: 4,
        input_ids: 0,
        output_ids: 0,
        products: Vec::new(),
    };
    let good = Model {
        key: Key {
            table: Range { address: 0, bytes: 64 },
            ..Key::default()
        },
        features: Vec::new(),
        program: Vec::new(),
        scratch_halves: 0,
        inputs: 0,
        outputs: 0,
    };
    assert_eq!(Tables::of(&network, &good).map(|t| t.bytes()), Some(64 + 16));
    let mut bad = good;
    bad.key.table.bytes = 66;
    assert!(Tables::of(&network, &bad).is_none());
}
