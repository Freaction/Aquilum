#![cfg(target_os = "android")]

use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::{JCharArray, JClass, JIntArray, JObject, JShortArray, JString, JValue};
use jni::sys::{jboolean, jint};
use jni::{Env, EnvUnowned, jni_sig, jni_str};
use std::fs::File;
use std::os::fd::FromRawFd;

pub use aquilum_native::AndroidApp;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    aquilum_native::android_main(app);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_MainActivity_onMicrophone<'local>(_: EnvUnowned<'local>, _: JClass<'local>, granted: jboolean) {
    aquilum_native::android_microphone(granted);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_Recording_onPlayback<'local>(_: EnvUnowned<'local>, _: JClass<'local>, rate: jint) {
    aquilum_native::android_playback(rate);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_Recording_onSound<'local>(mut env: EnvUnowned<'local>, _: JClass<'local>, lane: jint, samples: JShortArray<'local>, count: jint) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let Ok(count) = usize::try_from(count) else {
            aquilum_native::android_sound(lane, None);
            return Ok(());
        };
        let mut buffer = vec![0; count];
        samples.get_region(env, 0, &mut buffer)?;
        aquilum_native::android_sound(lane, Some(&buffer));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_ImeView_onImeState<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    session: jint,
    seq: jint,
    echo: jboolean,
    text: JCharArray<'local>,
    marks: JIntArray<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut units = vec![0; text.len(env)?];
        text.get_region(env, 0, &mut units)?;
        let mut points = [0; 5];
        marks.get_region(env, 0, &mut points)?;
        let unit = |value: jint| usize::try_from(value).ok();
        let [anchor, cursor, start, end, base] = points.map(unit);
        let state = aquilum_native::ImeState::from_utf16(String::from_utf16_lossy(&units), (anchor.unwrap_or(0), cursor.unwrap_or(0)), start.zip(end));
        aquilum_native::android_ime_state(aquilum_native::ImeMessage { session, seq, echo, base, state });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_ImeView_onImeAction<'local>(_: EnvUnowned<'local>, _: JClass<'local>, id: jint) -> jboolean {
    aquilum_native::android_ime_action(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_ImeView_onImeImage<'local>(mut env: EnvUnowned<'local>, _: JClass<'local>, path: JString<'local>) -> jboolean {
    env.with_env(|env| -> jni::errors::Result<jboolean> { Ok(aquilum_native::android_ime_image(path.try_to_string(env)?)) }).resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_DocumentActivity_onDocument<'local>(mut env: EnvUnowned<'local>, _: JClass<'local>, uri: JString<'local>) {
    env.with_env(|env| -> jni::errors::Result<()> {
        aquilum_native::android_document(if uri.is_null() { None } else { uri.try_to_string(env).ok() });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_MainActivity_onQuickNote<'local>(_: EnvUnowned<'local>, _: JClass<'local>, dictate: jboolean) {
    aquilum_native::android_quick_note(dictate);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_MainActivity_onSharing<'local>(_: EnvUnowned<'local>, _: JClass<'local>) {
    aquilum_native::android_sharing();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_MainActivity_onShare<'local>(mut env: EnvUnowned<'local>, _: JClass<'local>, title: JString<'local>, text: JString<'local>, files: JString<'local>) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let title = if title.is_null() { None } else { Some(title.try_to_string(env)?) };
        aquilum_native::android_share(title, text.try_to_string(env)?, files.try_to_string(env)?);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_MainActivity_onLink<'local>(mut env: EnvUnowned<'local>, _: JClass<'local>, link: JString<'local>) {
    env.with_env(|env| -> jni::errors::Result<()> {
        aquilum_native::android_link(link.try_to_string(env)?);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_dmitriy_aquilum_ExternalApiProvider_call<'local>(
    mut env: EnvUnowned<'local>,
    provider: JObject<'local>,
    data_dir: JString<'local>,
    method: JString<'local>,
    arguments: JString<'local>,
) -> jni::sys::jstring {
    env.with_env(|env| -> jni::errors::Result<jni::sys::jstring> {
        let data_dir = data_dir.try_to_string(env)?;
        let method = method.try_to_string(env)?;
        let arguments = arguments.try_to_string(env)?;
        let response = aquilum_native::external_api_call(std::path::Path::new(&data_dir), &method, &arguments, &mut |uri| open_content(env, &provider, uri));
        Ok(jni::objects::JString::from_str(env, &response)?.into_raw())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

fn open_content(env: &mut Env, provider: &JObject, uri: &str) -> std::io::Result<File> {
    let opened = JString::from_str(env, uri)
        .and_then(|uri| env.call_method(provider, jni_str!("openContent"), jni_sig!("(Ljava/lang/String;)I"), &[JValue::Object(&uri)]))
        .and_then(|fd| fd.i());
    match opened {
        Ok(fd) => Ok(unsafe { File::from_raw_fd(fd) }),
        Err(error) => {
            let error = env.exception_catch().err().unwrap_or(error);
            env.exception_clear();
            Err(std::io::Error::other(match error {
                Error::CaughtJavaException { msg, .. } => msg,
                other => other.to_string(),
            }))
        }
    }
}
