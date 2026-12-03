use std::rc::Rc;

fn main() {
    let name = Rc::new(String::from("Anoop"));
    let name_2 = Rc::clone(&name);
    {
        let name_3 = Rc::clone(&name);
        println!("total numbert of owners : {:?}", Rc::strong_count(&name));
        println!("{}, {}, {}", name, name_2, name_3);
    }

    println!("total numbert of owners : {:?}", Rc::strong_count(&name));
    println!("{}, {}", name, name_2);
}
