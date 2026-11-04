use super::*;

#[test]
fn generates_luhn_valid_cards_from_test_bins() {
    let out = payment(Args { count: 20, seed: Some(7) }).unwrap();
    assert_eq!(out.records.len(), 20);
    for record in &out.records {
        assert!(luhn_valid(&record.card_number), "{} fails Luhn", record.card_number);
        assert!(TEST_BINS.iter().any(|(bin, _, _)| record.card_number.starts_with(bin)));
        assert!(record.expiry.ends_with("/26") || record.expiry.ends_with("/27") || record.expiry.ends_with("/28") || record.expiry.ends_with("/29"));
    }
}

#[test]
fn seed_reproduces_and_amex_has_4_digit_cvv() {
    let a = payment(Args { count: 5, seed: Some(99) }).unwrap();
    let b = payment(Args { count: 5, seed: Some(99) }).unwrap();
    assert_eq!(a.records[0].card_number, b.records[0].card_number);
    let amex = a.records.iter().find(|r| r.network == "amex");
    if let Some(record) = amex {
        assert_eq!(record.cvv.len(), 4);
    }
}

#[test]
fn count_bounds() {
    let err = payment(Args { count: 0, seed: None }).unwrap_err();
    assert_eq!(err.code, "mock.bad_count");
    let err = payment(Args { count: 101, seed: None }).unwrap_err();
    assert_eq!(err.code, "mock.bad_count");
}

#[test]
fn statuses_are_from_enum() {
    let out = payment(Args { count: 50, seed: Some(3) }).unwrap();
    assert!(out.records.iter().all(|r| STATUSES.contains(&r.status)));
}
