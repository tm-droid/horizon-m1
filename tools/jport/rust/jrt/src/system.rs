//! java.lang.System: clocks and `System.out` / `System.err` (both write to stderr).
use super::string::display;
use super::*;
use std::any::Any;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

class!(PRINT_STREAM, "java/io/PrintStream", Some(&OBJECT), &[]);
struct PrintStream(bool);
/// Plain (non-mod) programs call this so `System.out` goes to real stdout; mods keep stderr.
pub fn use_real_stdout() {
    REAL_STDOUT.store(true, std::sync::atomic::Ordering::Relaxed);
}
static REAL_STDOUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl Object for PrintStream {
    fn class(&self) -> &'static Class {
        &PRINT_STREAM
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// @java field java/lang/System.out:Ljava/io/PrintStream;
pub fn out() -> Ref {
    static R: OnceLock<Ref> = OnceLock::new();
    R.get_or_init(|| rf(PrintStream(false))).clone()
}
/// @java field java/lang/System.err:Ljava/io/PrintStream;
pub fn err() -> Ref {
    static R: OnceLock<Ref> = OnceLock::new();
    R.get_or_init(|| rf(PrintStream(true))).clone()
}

/// @java static java/lang/System.currentTimeMillis()J
pub fn current_time_millis() -> Result<i64, Throw> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64))
}
/// @java static java/lang/System.nanoTime()J
pub fn nano_time() -> Result<i64, Throw> {
    static START: OnceLock<Instant> = OnceLock::new();
    Ok(START.get_or_init(Instant::now).elapsed().as_nanos() as i64)
}
/// @java static java/lang/System.identityHashCode(Ljava/lang/Object;)I
pub fn identity_hash_code(o: &Ref) -> Result<i32, Throw> {
    Ok(if o.is_none() { 0 } else { identity_hash(o) })
}
/// @java static java/lang/System.lineSeparator()Ljava/lang/String;
pub fn line_separator() -> Result<Ref, Throw> {
    Ok(jstr("\n"))
}

fn emit(this: &Ref, s: &str, nl: bool) -> Result<(), Throw> {
    let is_err = req::<PrintStream>(this)?.0;
    if !is_err && REAL_STDOUT.load(std::sync::atomic::Ordering::Relaxed) {
        if nl {
            println!("{s}");
        } else {
            print!("{s}");
        }
    } else if nl {
        eprintln!("{s}");
    } else {
        eprint!("{s}");
    }
    Ok(())
}
/// @java virtual java/io/PrintStream.println()V
pub fn println(this: &Ref) -> Result<(), Throw> {
    emit(this, "", true)
}
/// @java virtual java/io/PrintStream.println(Ljava/lang/String;)V java/io/PrintStream.println(Ljava/lang/Object;)V
pub fn println_obj(this: &Ref, o: &Ref) -> Result<(), Throw> {
    emit(this, &display(o)?, true)
}
/// @java virtual java/io/PrintStream.println(I)V
pub fn println_i(this: &Ref, v: i32) -> Result<(), Throw> {
    emit(this, &v.to_string(), true)
}
/// @java virtual java/io/PrintStream.println(J)V
pub fn println_j(this: &Ref, v: i64) -> Result<(), Throw> {
    emit(this, &v.to_string(), true)
}
/// @java virtual java/io/PrintStream.println(Z)V
pub fn println_z(this: &Ref, v: bool) -> Result<(), Throw> {
    emit(this, &v.to_string(), true)
}
/// @java virtual java/io/PrintStream.println(C)V
pub fn println_c(this: &Ref, v: u16) -> Result<(), Throw> {
    emit(this, &String::from_utf16_lossy(&[v]), true)
}
/// @java virtual java/io/PrintStream.println(F)V
pub fn println_f(this: &Ref, v: f32) -> Result<(), Throw> {
    emit(this, &string::fmt_f32(v), true)
}
/// @java virtual java/io/PrintStream.println(D)V
pub fn println_d(this: &Ref, v: f64) -> Result<(), Throw> {
    emit(this, &string::fmt_f64(v), true)
}
/// @java virtual java/io/PrintStream.print(Ljava/lang/String;)V java/io/PrintStream.print(Ljava/lang/Object;)V
pub fn print_obj(this: &Ref, o: &Ref) -> Result<(), Throw> {
    emit(this, &display(o)?, false)
}
/// @java virtual java/io/PrintStream.print(I)V
pub fn print_i(this: &Ref, v: i32) -> Result<(), Throw> {
    emit(this, &v.to_string(), false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clocks_and_streams() {
        let a = nano_time().unwrap();
        assert!(nano_time().unwrap() >= a);
        assert!(current_time_millis().unwrap() > 1_600_000_000_000);
        println_obj(&out(), &jstr("system test line")).unwrap();
        assert!(println_obj(&None, &None).is_err());
        assert!(!ref_eq(&out(), &err()));
    }
}
