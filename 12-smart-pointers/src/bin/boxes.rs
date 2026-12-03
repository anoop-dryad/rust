use crate::List::Nil;

fn main() {
    let b = Box::new(5);
    println!("{b}");

    recursive_check();
}

#[derive(Debug)]
#[allow(unused)]
enum List {
    Cons(i32, Box<List>),
    Nil,
}

fn recursive_check() {
    let rcheck = List::Cons(1, Box::new(List::Cons(2, Box::new(Nil))));
    println!("{rcheck:?}")
}
