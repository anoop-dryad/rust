pub fn double(num: i32) -> i32 {
    if num < 0 {
        panic!("invalid number")
    }
    num * 2
}
#[allow(dead_code)]
fn secret_helper(num: i32) -> i32 {
    num + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles() {
        assert_eq!(double(10), 20);
    }

    #[test]
    fn wrong_doubles() {
        assert_ne!(double(10), 30);
    }

    #[test]
    #[should_panic]
    fn should_panic_double() {
        assert_eq!(double(-10), 20)
    }

    #[test]
    fn parse_test() -> Result<(), std::num::ParseIntError> {
        let n: i32 = "42".parse()?;
        assert_eq!(n, 42);
        Ok(())
    }

    #[test]
    fn helper_works() {
        assert_eq!(secret_helper(2), 3);
    }
}
