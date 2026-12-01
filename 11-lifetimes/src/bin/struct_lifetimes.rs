#[derive(Debug)]
struct Person<'a> {
    name: &'a str,
}

fn main() {
    let anoop;
    {
        let owner = String::from("Anoop");
        anoop = Person { name: &owner };
        println!("{}", anoop.name);
    } // owner dies here
    // println!("{}", anoop.name); // E0597 — anoop's borrowed text is gone
}
