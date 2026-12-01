fn main() {
    let r;
    {
        let x = 10;
        r = &x;
        println!("{r}");
    }
}
