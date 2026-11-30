use testing::double;

#[test]
fn double_from_outside() {
    assert_eq!(double(10), 20);
}

// #[test]
// fn helper_works() {
//     assert_eq!(secret_helper(2), 3);
// }
