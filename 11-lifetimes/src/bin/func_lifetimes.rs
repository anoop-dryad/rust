fn main() {
    let result;
    let x = 10;
    {
        let y = 20;
        result = longest(&x, &y);
        println!("{result}");
    }
}

fn longest<'a>(a: &'a i32, b: &'a i32) -> &'a i32 {
    if a > b { a } else { b }
}
