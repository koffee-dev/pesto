//! JNI bindings shared by Android and the desktop JVM.

use jni::objects::JClass;
use jni::sys::jstring;
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_version(env: JNIEnv, _class: JClass) -> jstring {
    env.new_string(pesto_engine::VERSION)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
