use homns::{Client, ClientError, Database};
use sha3::{Digest, Sha3_256};

fn sample() -> (Database, Client) {
    let db = Database::from_records(8, 2, &[b"alpha", b"bravo bravo", b""]).unwrap();
    let client = Client::new(db.params(), db.a_seed(), &db.hint()).unwrap();
    (db, client)
}

fn sha3_hex(bytes: &[u8]) -> String {
    hex::encode(Sha3_256::digest(bytes))
}

#[test]
fn known_answer_exchange() {
    let (db, client) = sample();
    let query = client.query(1, [9; 32]).unwrap();
    assert_eq!(query.len(), 48);
    assert_eq!(
        sha3_hex(&query),
        "80f2c7f97cb43eff2c6281587a217e7816844510ecf50f890fef05050686f9b3"
    );
    let answer = db.answer(&query).unwrap();
    assert_eq!(answer.len(), 64);
    assert_eq!(
        sha3_hex(&answer),
        "1a5a672f2bdd9f1eefa4a7ae4e0506ae3768f4f759379f4fad20b104b4b4cc03"
    );
    assert_eq!(client.recover([9; 32], &answer).unwrap(), b"bravo bravo");
}

#[test]
fn every_record_round_trips_at_default_dimensions() {
    let records: Vec<Vec<u8>> = (0u8..4)
        .map(|r| {
            (0..4092u32)
                .map(|i| (i as u8).wrapping_mul(31).wrapping_add(r))
                .collect()
        })
        .collect();
    let refs: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let db = Database::from_records(256, 16, &refs).unwrap();
    let client = Client::new(db.params(), db.a_seed(), &db.hint()).unwrap();
    for (index, record) in records.iter().enumerate() {
        let seed = [index as u8 + 1; 32];
        let answer = db.answer(&client.query(index, seed).unwrap()).unwrap();
        assert_eq!(&client.recover(seed, &answer).unwrap(), record);
    }
}

#[test]
fn non_utf8_and_empty_records_are_byte_exact() {
    let db = Database::from_records(8, 2, &[&[0xff, 0x00, 0xfe], b""]).unwrap();
    let client = Client::new(db.params(), db.a_seed(), &db.hint()).unwrap();
    let first = db.answer(&client.query(0, [3; 32]).unwrap()).unwrap();
    assert_eq!(client.recover([3; 32], &first).unwrap(), [0xff, 0x00, 0xfe]);
    let second = db.answer(&client.query(1, [4; 32]).unwrap()).unwrap();
    assert_eq!(client.recover([4; 32], &second).unwrap(), b"");
}

#[test]
fn query_length_is_independent_of_the_record() {
    let (_, client) = sample();
    assert_eq!(
        client.query(0, [1; 32]).unwrap().len(),
        client.query(2, [1; 32]).unwrap().len()
    );
}

#[test]
fn rejects_bad_inputs() {
    let (db, client) = sample();
    assert!(matches!(
        client.query(3, [0; 32]),
        Err(ClientError::RecordOutOfRange {
            record: 3,
            records: 3
        })
    ));
    assert!(matches!(
        client.recover([0; 32], &[0u8; 63]),
        Err(ClientError::AnswerLength {
            expected: 64,
            actual: 63
        })
    ));
    assert!(matches!(
        Client::new(db.params(), db.a_seed(), &[0u8; 5]),
        Err(ClientError::HintLength {
            expected: 32_768,
            actual: 5
        })
    ));
}

#[test]
fn wrong_seed_does_not_return_the_record() {
    let (db, client) = sample();
    let answer = db.answer(&client.query(1, [9; 32]).unwrap()).unwrap();
    assert_ne!(
        client.recover([8; 32], &answer).ok().as_deref(),
        Some(&b"bravo bravo"[..])
    );
}

#[test]
#[ignore]
fn round_trips_at_the_column_limit() {
    let records: Vec<Vec<u8>> = (0u32..256).map(|r| vec![r as u8; 4092]).collect();
    let refs: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let db = Database::from_records(256, 16, &refs).unwrap();
    let client = Client::new(db.params(), db.a_seed(), &db.hint()).unwrap();
    for index in [0usize, 17, 128, 255] {
        let seed = [index as u8; 32];
        let answer = db.answer(&client.query(index, seed).unwrap()).unwrap();
        assert_eq!(client.recover(seed, &answer).unwrap(), records[index]);
    }
}
