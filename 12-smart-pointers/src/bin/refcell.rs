use std::cell::RefCell;
use std::rc::Rc;

#[allow(unused)]
fn main() {
    let name = RefCell::new(String::from("Anoop"));
    name.borrow_mut().push_str(" KS"); // just for update
    println!("{}", name.borrow());

    let ref_name = Rc::new(RefCell::new(String::from("Anoop")));
    let ref_1 = Rc::clone(&ref_name);
    let ref_2 = Rc::clone(&ref_name);

    *ref_1.borrow_mut() = String::from("Manasa Sanker"); // * replaces the whole string

    println!("{}", ref_name.borrow());

    let a = ref_1.borrow_mut();
    let b = ref_2.borrow_mut(); // instead of compile time we will be getting runtime error. please be aware.

    println!("{}, {}", a, b);
}
