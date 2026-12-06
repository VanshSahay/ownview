use std::cell::RefCell;
use std::ops::{Deref, DerefMut};
use std::panic::Location;

type Entry = (&'static str, String, String, u32);

thread_local!(static LOG: RefCell<Vec<Entry>> = RefCell::new(Vec::new()));

fn log(k: &'static str, a: &str, b: &str, line: u32) {
    LOG.with(|l| l.borrow_mut().push((k, a.into(), b.into(), line)))
}

pub struct Own<T> {
    name: String,
    line: u32,
    val: Option<T>,
}

pub struct Shared<'a, T>(&'a Own<T>, u32);
pub struct Mut<'a, T>(&'a mut Own<T>, u32);

impl<T> Own<T> {
    #[track_caller]
    pub fn new(name: &str, val: T) -> Self {
        let line = Location::caller().line();
        log("create", name, "", line);
        Self { name: name.into(), line, val: Some(val) }
    }

    #[track_caller]
    pub fn mv(mut self, to: &str) -> Own<T> {
        let line = Location::caller().line();
        log("move", &self.name, to, line);
        Own { name: to.into(), line, val: self.val.take() }
    }

    #[track_caller]
    pub fn dup(&self, to: &str) -> Own<T>
    where
        T: Clone,
    {
        let line = Location::caller().line();
        log("create", to, &format!("clone of {}", self.name), line);
        Own { name: to.into(), line, val: self.val.clone() }
    }

    #[track_caller]
    pub fn borrow(&self) -> Shared<'_, T> {
        let line = Location::caller().line();
        log("borrow", &self.name, "&", line);
        Shared(self, line)
    }

    #[track_caller]
    pub fn borrow_mut(&mut self) -> Mut<'_, T> {
        let line = Location::caller().line();
        log("borrow", &self.name, "&mut", line);
        Mut(self, line)
    }
}

impl<T> Drop for Own<T> {
    fn drop(&mut self) {
        if self.val.is_some() {
            log("drop", &self.name, "", self.line)
        }
    }
}

impl<T> Deref for Shared<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0.val.as_ref().unwrap()
    }
}

impl<T> Deref for Mut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0.val.as_ref().unwrap()
    }
}

impl<T> DerefMut for Mut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.val.as_mut().unwrap()
    }
}

impl<T> Drop for Shared<'_, T> {
    fn drop(&mut self) {
        log("release", &self.0.name, "&", self.1)
    }
}

impl<T> Drop for Mut<'_, T> {
    fn drop(&mut self) {
        log("release", &self.0.name, "&mut", self.1)
    }
}

pub fn run(f: impl FnOnce()) {
    f();
    let events: Vec<String> = LOG.with(|l| {
        l.borrow_mut().drain(..).map(|(k, a, b, n)| format!("[{k:?},{a:?},{b:?},{n}]")).collect()
    });
    println!("OWNVIEW:[{}]", events.join(","));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_does_not_drop_source() {
        let base = line!();
        {
            let s = Own::new("s", 1);
            let _t = s.mv("t");
        }
        let seen: Vec<_> = LOG.with(|l| l.borrow().iter().map(|e| (e.0, e.1.clone(), e.3)).collect());
        assert_eq!(seen, [("create", "s".into(), base + 2), ("move", "s".into(), base + 3), ("drop", "t".into(), base + 3)]);
    }
}
