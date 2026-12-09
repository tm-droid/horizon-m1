//! org.slf4j: stderr `[name] LEVEL msg`.
use crate::jrt::string::display;
use crate::jrt::*;
use std::any::Any;

/// @javaclass org/slf4j/Logger - - interface
pub static LOGGER: Class = Class { name: "org/slf4j/Logger", super_class: None, interfaces: &[] };
/// @javaclass org/slf4j/LoggerFactory java/lang/Object - class
pub static LOGGER_FACTORY: Class = Class { name: "org/slf4j/LoggerFactory", super_class: Some(&OBJECT), interfaces: &[] };

pub struct LoggerObj(pub String);
impl Object for LoggerObj {
    fn class(&self) -> &'static Class {
        &LOGGER
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// @java static org/slf4j/LoggerFactory.getLogger(Ljava/lang/String;)Lorg/slf4j/Logger;
pub fn get_logger(name: &Ref) -> Result<Ref, Throw> {
    Ok(rf(LoggerObj(display(name)?)))
}

fn log(this: &Ref, level: &str, msg: &Ref) -> Result<(), Throw> {
    let l = req::<LoggerObj>(this)?;
    let m = if msg.is_none() { "null".to_string() } else { display(msg)? };
    eprintln!("[{}] {level} {m}", l.0);
    Ok(())
}
/// @java virtual org/slf4j/Logger.error(Ljava/lang/String;)V
pub fn error(this: &Ref, msg: &Ref) -> Result<(), Throw> {
    log(this, "ERROR", msg)
}
/// @java virtual org/slf4j/Logger.warn(Ljava/lang/String;)V
pub fn warn(this: &Ref, msg: &Ref) -> Result<(), Throw> {
    log(this, "WARN", msg)
}
/// @java virtual org/slf4j/Logger.info(Ljava/lang/String;)V
pub fn info(this: &Ref, msg: &Ref) -> Result<(), Throw> {
    log(this, "INFO", msg)
}
/// @java virtual org/slf4j/Logger.debug(Ljava/lang/String;)V
pub fn debug(this: &Ref, msg: &Ref) -> Result<(), Throw> {
    log(this, "DEBUG", msg)
}
