//! Throwables with the Java class hierarchy.
use super::*;

pub struct Throwable {
    pub class: &'static Class,
    pub message: Option<String>,
    pub cause: Field<Ref>,
}

impl Throwable {
    pub fn new(class: &'static Class, message: Option<String>, cause: Ref) -> Self {
        Throwable { class, message, cause: Field::new(cause) }
    }
}

impl Object for Throwable {
    fn class(&self) -> &'static Class {
        self.class
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        let n = self.class.java_name();
        Ok(jstr(&match &self.message {
            Some(m) => format!("{n}: {m}"),
            None => n,
        }))
    }
}

use std::any::Any;

fn opt_msg(m: &Ref) -> Option<String> {
    downcast::<JString>(m).map(|s| s.rust())
}

macro_rules! exc {
    ($cls:ident, $name:expr, $sup:ident, $new:ident, $newm:ident, $newc:ident) => {
        class!($cls, $name, Some(&$sup), &[]);
        pub fn $new() -> Result<Ref, Throw> {
            Ok(rf(Throwable::new(&$cls, None, None)))
        }
        pub fn $newm(msg: Ref) -> Result<Ref, Throw> {
            Ok(rf(Throwable::new(&$cls, opt_msg(&msg), None)))
        }
        pub fn $newc(msg: Ref, cause: Ref) -> Result<Ref, Throw> {
            Ok(rf(Throwable::new(&$cls, opt_msg(&msg), cause)))
        }
    };
}

exc!(THROWABLE, "java/lang/Throwable", OBJECT, new_throwable, new_throwable_msg, new_throwable_cause);
exc!(EXCEPTION, "java/lang/Exception", THROWABLE, new_exception, new_exception_msg, new_exception_cause);
exc!(ERROR, "java/lang/Error", THROWABLE, new_error, new_error_msg, new_error_cause);
exc!(RUNTIME_EXCEPTION, "java/lang/RuntimeException", EXCEPTION, new_runtime_exception, new_runtime_exception_msg, new_runtime_exception_cause);
exc!(NULL_POINTER_EXCEPTION, "java/lang/NullPointerException", RUNTIME_EXCEPTION, new_null_pointer_exception, new_null_pointer_exception_msg, new_null_pointer_exception_cause);
exc!(ARITHMETIC_EXCEPTION, "java/lang/ArithmeticException", RUNTIME_EXCEPTION, new_arithmetic_exception, new_arithmetic_exception_msg, new_arithmetic_exception_cause);
exc!(CLASS_CAST_EXCEPTION, "java/lang/ClassCastException", RUNTIME_EXCEPTION, new_class_cast_exception, new_class_cast_exception_msg, new_class_cast_exception_cause);
exc!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "java/lang/IndexOutOfBoundsException", RUNTIME_EXCEPTION, new_index_out_of_bounds_exception, new_index_out_of_bounds_exception_msg, new_index_out_of_bounds_exception_cause);
exc!(ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, "java/lang/ArrayIndexOutOfBoundsException", INDEX_OUT_OF_BOUNDS_EXCEPTION, new_array_index_out_of_bounds_exception, new_array_index_out_of_bounds_exception_msg, new_array_index_out_of_bounds_exception_cause);
exc!(STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION, "java/lang/StringIndexOutOfBoundsException", INDEX_OUT_OF_BOUNDS_EXCEPTION, new_string_index_out_of_bounds_exception, new_string_index_out_of_bounds_exception_msg, new_string_index_out_of_bounds_exception_cause);
exc!(ILLEGAL_ARGUMENT_EXCEPTION, "java/lang/IllegalArgumentException", RUNTIME_EXCEPTION, new_illegal_argument_exception, new_illegal_argument_exception_msg, new_illegal_argument_exception_cause);
exc!(ILLEGAL_STATE_EXCEPTION, "java/lang/IllegalStateException", RUNTIME_EXCEPTION, new_illegal_state_exception, new_illegal_state_exception_msg, new_illegal_state_exception_cause);
exc!(NUMBER_FORMAT_EXCEPTION, "java/lang/NumberFormatException", ILLEGAL_ARGUMENT_EXCEPTION, new_number_format_exception, new_number_format_exception_msg, new_number_format_exception_cause);
exc!(UNSUPPORTED_OPERATION_EXCEPTION, "java/lang/UnsupportedOperationException", RUNTIME_EXCEPTION, new_unsupported_operation_exception, new_unsupported_operation_exception_msg, new_unsupported_operation_exception_cause);
exc!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "java/lang/NegativeArraySizeException", RUNTIME_EXCEPTION, new_negative_array_size_exception, new_negative_array_size_exception_msg, new_negative_array_size_exception_cause);
exc!(NO_SUCH_ELEMENT_EXCEPTION, "java/util/NoSuchElementException", RUNTIME_EXCEPTION, new_no_such_element_exception, new_no_such_element_exception_msg, new_no_such_element_exception_cause);
exc!(LINKAGE_ERROR, "java/lang/LinkageError", ERROR, new_linkage_error, new_linkage_error_msg, new_linkage_error_cause);
exc!(INCOMPATIBLE_CLASS_CHANGE_ERROR, "java/lang/IncompatibleClassChangeError", LINKAGE_ERROR, new_incompatible_class_change_error, new_incompatible_class_change_error_msg, new_incompatible_class_change_error_cause);
exc!(ABSTRACT_METHOD_ERROR, "java/lang/AbstractMethodError", INCOMPATIBLE_CLASS_CHANGE_ERROR, new_abstract_method_error, new_abstract_method_error_msg, new_abstract_method_error_cause);
exc!(NO_CLASS_DEF_FOUND_ERROR, "java/lang/NoClassDefFoundError", LINKAGE_ERROR, new_no_class_def_found_error, new_no_class_def_found_error_msg, new_no_class_def_found_error_cause);

pub fn throw_new(class: &'static Class, msg: Option<String>) -> Throw {
    Throw(rf(Throwable::new(class, msg, None)))
}
pub fn npe() -> Throw {
    throw_new(&NULL_POINTER_EXCEPTION, None)
}
pub fn arithmetic(msg: &str) -> Throw {
    throw_new(&ARITHMETIC_EXCEPTION, Some(msg.into()))
}
pub fn class_cast(msg: &str) -> Throw {
    throw_new(&CLASS_CAST_EXCEPTION, Some(msg.into()))
}
pub fn aioobe(index: i32, len: usize) -> Throw {
    throw_new(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, Some(format!("Index {index} out of bounds for length {len}")))
}
pub fn ioobe(index: i64, len: usize) -> Throw {
    throw_new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, Some(format!("Index {index} out of bounds for length {len}")))
}
pub fn sioobe(msg: String) -> Throw {
    throw_new(&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION, Some(msg))
}
pub fn negative_size(n: i32) -> Throw {
    throw_new(&NEGATIVE_ARRAY_SIZE_EXCEPTION, Some(n.to_string()))
}
pub fn nsee(msg: &str) -> Throw {
    throw_new(&NO_SUCH_ELEMENT_EXCEPTION, Some(msg.into()))
}
pub fn uoe(msg: &str) -> Throw {
    throw_new(&UNSUPPORTED_OPERATION_EXCEPTION, Some(msg.into()))
}
pub fn iae(msg: &str) -> Throw {
    throw_new(&ILLEGAL_ARGUMENT_EXCEPTION, Some(msg.into()))
}
pub fn ise(msg: &str) -> Throw {
    throw_new(&ILLEGAL_STATE_EXCEPTION, Some(msg.into()))
}
pub fn nfe(msg: &str) -> Throw {
    throw_new(&NUMBER_FORMAT_EXCEPTION, Some(msg.into()))
}
pub fn abstract_method(m: &str) -> Throw {
    throw_new(&ABSTRACT_METHOD_ERROR, Some(m.into()))
}
pub fn no_class_def(name: &str) -> Throw {
    throw_new(&NO_CLASS_DEF_FOUND_ERROR, Some(format!("Could not initialize class {}", name.replace('/', "."))))
}

/// @java virtual java/lang/Throwable.getMessage()Ljava/lang/String; java/lang/Exception.getMessage()Ljava/lang/String; java/lang/RuntimeException.getMessage()Ljava/lang/String;
pub fn get_message(this: &Ref) -> Result<Ref, Throw> {
    Ok(req::<Throwable>(this)?.message.as_deref().and_then(jstr))
}
/// @java virtual java/lang/Throwable.getCause()Ljava/lang/Throwable; java/lang/Exception.getCause()Ljava/lang/Throwable; java/lang/RuntimeException.getCause()Ljava/lang/Throwable;
pub fn get_cause(this: &Ref) -> Result<Ref, Throw> {
    Ok(req::<Throwable>(this)?.cause.get())
}
/// @java virtual java/lang/Throwable.printStackTrace()V java/lang/Exception.printStackTrace()V java/lang/RuntimeException.printStackTrace()V
pub fn print_stack_trace(this: &Ref) -> Result<(), Throw> {
    let s = obj_to_string(this)?;
    eprintln!("{}", string::display(&s)?);
    Ok(())
}
