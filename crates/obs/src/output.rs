use std::{
    ffi::{CStr, c_char, c_void},
    fmt,
    ptr::{self, NonNull},
    sync::mpsc::Sender,
};

use crate::{AudioEncoder, Canvas, Data, Obs, VideoEncoder, c_text, from_c};

/// What happened to an output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputEvent {
    Started,
    Stopped(StopReason),
    /// The connection was lost; `libobs` is trying again.
    Reconnecting,
    Reconnected,
}

/// Why an output ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// Someone asked for it.
    Requested,
    BadPath,
    ConnectFailed,
    /// The server refused the stream key.
    InvalidStream,
    Disconnected,
    NoSpace,
    EncodeError,
    Unsupported,
    Other,
}

impl StopReason {
    fn from_code(code: i32) -> Self {
        const SUCCESS: i32 = obs_sys::OBS_OUTPUT_SUCCESS as i32;
        match code {
            SUCCESS => Self::Requested,
            obs_sys::OBS_OUTPUT_BAD_PATH => Self::BadPath,
            obs_sys::OBS_OUTPUT_CONNECT_FAILED => Self::ConnectFailed,
            obs_sys::OBS_OUTPUT_INVALID_STREAM => Self::InvalidStream,
            obs_sys::OBS_OUTPUT_DISCONNECTED => Self::Disconnected,
            obs_sys::OBS_OUTPUT_NO_SPACE => Self::NoSpace,
            obs_sys::OBS_OUTPUT_ENCODE_ERROR => Self::EncodeError,
            obs_sys::OBS_OUTPUT_UNSUPPORTED | obs_sys::OBS_OUTPUT_HDR_DISABLED => Self::Unsupported,
            _ => Self::Other,
        }
    }
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Requested => "Stopped.",
            Self::BadPath => "The address or file location is not valid.",
            Self::ConnectFailed => "Could not connect to the server. Check your internet.",
            Self::InvalidStream => "The server refused the stream. Check the stream key.",
            Self::Disconnected => "The connection was lost.",
            Self::NoSpace => "The disk is full.",
            Self::EncodeError => "The video encoder stopped working. Try another encoder.",
            Self::Unsupported => "This output does not support the current settings.",
            Self::Other => "Stopped because of an error. The log has details.",
        })
    }
}

/// A recording or stream.
#[derive(Debug)]
pub struct Output {
    raw: NonNull<obs_sys::obs_output_t>,
    // `libobs` does not take references to these, so they must outlive `raw`.
    encoders: Option<(VideoEncoder, Vec<AudioEncoder>)>,
    service: Option<Service>,
    listener: Box<Listener>,
    _core: Obs,
}

#[derive(Debug)]
struct Listener {
    id: u64,
    events: Sender<(u64, OutputEvent)>,
}

type Callback = unsafe extern "C" fn(*mut c_void, *mut obs_sys::calldata_t);

const SIGNALS: [(&CStr, Callback); 4] = [
    (c"start", on_start),
    (c"stop", on_stop),
    (c"reconnect", on_reconnect),
    (c"reconnect_success", on_reconnected),
];

impl Output {
    /// `kind` is a `libobs` output type such as `mp4_output`. Events arrive in
    /// `events` with `id`.
    pub fn new(
        core: &Obs,
        kind: &str,
        name: &str,
        settings: &Data,
        id: u64,
        events: Sender<(u64, OutputEvent)>,
    ) -> Option<Self> {
        let (kind, name) = (c_text(kind), c_text(name));
        let listener = Box::new(Listener { id, events });
        // SAFETY: the core is running, `libobs` copies the strings and settings,
        // and `drop` disconnects the listener before it is freed.
        unsafe {
            let raw = NonNull::new(obs_sys::obs_output_create(
                kind.as_ptr(),
                name.as_ptr(),
                settings.as_ptr(),
                ptr::null_mut(),
            ))?;
            let output = Self {
                raw,
                encoders: None,
                service: None,
                listener,
                _core: core.clone(),
            };
            let handler = obs_sys::obs_output_get_signal_handler(raw.as_ptr());
            for (signal, callback) in SIGNALS {
                obs_sys::signal_handler_connect(
                    handler,
                    signal.as_ptr(),
                    Some(callback),
                    output.listener(),
                );
            }
            Some(output)
        }
    }

    /// Each audio encoder becomes a track. Call this before the output starts.
    pub fn set_encoders(&mut self, video: &VideoEncoder, audio: Vec<AudioEncoder>) {
        // SAFETY: all are alive, and the output keeps them below.
        unsafe {
            obs_sys::obs_output_set_video_encoder(self.raw.as_ptr(), video.as_ptr());
            for (track, audio) in audio.iter().enumerate() {
                obs_sys::obs_output_set_audio_encoder(self.raw.as_ptr(), audio.as_ptr(), track);
            }
        }
        self.encoders = Some((video.clone(), audio));
    }

    /// Gives the pictures of a canvas to an output that does not encode, such as
    /// a virtual camera. It must stop before the canvas changes its size. Call
    /// this before the output starts.
    pub fn set_pictures(&self, canvas: &Canvas) {
        // SAFETY: both are alive. Without sound, the last one may be null.
        unsafe {
            obs_sys::obs_output_set_media(self.raw.as_ptr(), canvas.video(), ptr::null_mut());
        }
    }

    /// Sends the stream to a server. `kind` is a `libobs` service type such as
    /// `rtmp_custom`. The key is in its settings and goes to `libobs` only. Call
    /// this before the output starts.
    pub fn set_service(&mut self, kind: &str, settings: &Data) -> bool {
        let Some(service) = Service::new(kind, settings) else {
            return false;
        };
        // SAFETY: both are alive, and the output keeps the service below.
        unsafe { obs_sys::obs_output_set_service(self.raw.as_ptr(), service.0.as_ptr()) };
        self.service = Some(service);
        true
    }

    /// Sends everything later, also after a reconnection. Call this before the
    /// output starts.
    pub fn set_delay(&self, seconds: u32) {
        // SAFETY: the output is alive.
        unsafe {
            obs_sys::obs_output_set_delay(
                self.raw.as_ptr(),
                seconds,
                obs_sys::OBS_OUTPUT_DELAY_PRESERVE,
            );
        }
    }

    /// Starts in the background; an event tells when it runs. Returns `false`
    /// if it cannot start at all; then no event follows.
    pub fn start(&self) -> bool {
        // SAFETY: the output is alive.
        unsafe { obs_sys::obs_output_start(self.raw.as_ptr()) }
    }

    /// Stops in the background; `Stopped` tells when it is done.
    pub fn stop(&self) {
        // SAFETY: the output is alive.
        unsafe { obs_sys::obs_output_stop(self.raw.as_ptr()) }
    }

    /// Stops without sending what still waits in the delay.
    pub fn stop_now(&self) {
        // SAFETY: the output is alive.
        unsafe { obs_sys::obs_output_force_stop(self.raw.as_ptr()) }
    }

    pub fn is_active(&self) -> bool {
        // SAFETY: the output is alive.
        unsafe { obs_sys::obs_output_active(self.raw.as_ptr()) }
    }

    /// The last error in the words of the output, if it gave one.
    pub fn last_error(&self) -> Option<String> {
        // SAFETY: the output is alive and the text is copied.
        let error = unsafe { from_c(obs_sys::obs_output_get_last_error(self.raw.as_ptr())) };
        (!error.is_empty()).then_some(error)
    }

    pub fn as_ptr(&self) -> *mut obs_sys::obs_output_t {
        self.raw.as_ptr()
    }

    pub fn total_bytes(&self) -> u64 {
        // SAFETY: the output is alive.
        unsafe { obs_sys::obs_output_get_total_bytes(self.raw.as_ptr()) }
    }

    /// Frames that the network was too slow for, and all frames.
    pub fn dropped_frames(&self) -> (u32, u32) {
        // SAFETY: the output is alive.
        let (dropped, total) = unsafe {
            (
                obs_sys::obs_output_get_frames_dropped(self.raw.as_ptr()),
                obs_sys::obs_output_get_total_frames(self.raw.as_ptr()),
            )
        };
        (dropped.max(0) as u32, total.max(0) as u32)
    }

    /// Pauses or resumes a recording. All that shares its encoders pauses with
    /// it. Returns `false` if that is not possible now.
    pub fn pause(&self, on: bool) -> bool {
        // SAFETY: the output is alive.
        unsafe { obs_sys::obs_output_pause(self.raw.as_ptr(), on) }
    }

    /// Calls a procedure, such as `save` of a replay buffer, with texts as its
    /// parameters.
    pub fn call(&self, procedure: &str, texts: &[(&str, &str)]) -> bool {
        let procedure = c_text(procedure);
        // SAFETY: the output is alive. All zeros is an empty parameter list, which
        // `libobs` grows with its own memory and copies the texts into. A text is
        // passed with its final zero, as `calldata_set_string` does.
        unsafe {
            let mut parameters: obs_sys::calldata_t = std::mem::zeroed();
            for (name, text) in texts {
                let (name, text) = (c_text(name), c_text(text));
                let bytes = text.as_bytes_with_nul();
                obs_sys::calldata_set_data(
                    &mut parameters,
                    name.as_ptr(),
                    bytes.as_ptr().cast(),
                    bytes.len(),
                );
            }
            let called = obs_sys::proc_handler_call(
                obs_sys::obs_output_get_proc_handler(self.raw.as_ptr()),
                procedure.as_ptr(),
                &mut parameters,
            );
            obs_sys::bfree(parameters.stack.cast());
            called
        }
    }

    fn listener(&self) -> *mut c_void {
        (&raw const *self.listener).cast_mut().cast()
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: this matches the calls in `new`. Disconnecting waits for a
        // running callback, so the listener can be freed afterwards.
        unsafe {
            let handler = obs_sys::obs_output_get_signal_handler(self.raw.as_ptr());
            for (signal, callback) in SIGNALS {
                obs_sys::signal_handler_disconnect(
                    handler,
                    signal.as_ptr(),
                    Some(callback),
                    self.listener(),
                );
            }
            obs_sys::obs_output_release(self.raw.as_ptr());
        }
    }
}

impl Obs {
    /// The kinds of outputs that the loaded modules offer.
    pub fn output_kinds(&self) -> Vec<String> {
        let mut kinds = Vec::new();
        let mut kind: *const c_char = ptr::null();
        // SAFETY: the core is running, `kind` is writable, and the text is copied.
        unsafe {
            while obs_sys::obs_enum_output_types(kinds.len(), &mut kind) {
                kinds.push(from_c(kind));
            }
        }
        kinds
    }
}

/// Holds the server and stream key.
#[derive(Debug)]
struct Service(NonNull<obs_sys::obs_service_t>);

impl Service {
    fn new(kind: &str, settings: &Data) -> Option<Self> {
        let kind = c_text(kind);
        // SAFETY: `libobs` copies the strings and settings.
        NonNull::new(unsafe {
            obs_sys::obs_service_create_private(
                kind.as_ptr(),
                c"stream".as_ptr(),
                settings.as_ptr(),
            )
        })
        .map(Self)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: `self` owns this reference.
        unsafe { obs_sys::obs_service_release(self.0.as_ptr()) }
    }
}

/// # Safety
///
/// `listener` must come from [`Output::listener`] of a connected output.
unsafe fn send(listener: *mut c_void, event: OutputEvent) {
    // SAFETY: guaranteed by the caller.
    let listener = unsafe { &*listener.cast::<Listener>() };
    // Nobody listens any more while the app closes.
    let _ = listener.events.send((listener.id, event));
}

unsafe extern "C" fn on_start(listener: *mut c_void, _: *mut obs_sys::calldata_t) {
    // SAFETY: `new` connected this with a listener.
    unsafe { send(listener, OutputEvent::Started) }
}

unsafe extern "C" fn on_stop(listener: *mut c_void, data: *mut obs_sys::calldata_t) {
    // `libobs` stores `int` parameters as `long long`.
    let mut code: i64 = 0;
    // SAFETY: `new` connected this with a listener, and `code` has the size
    // that is passed.
    unsafe {
        obs_sys::calldata_get_data(
            data,
            c"code".as_ptr(),
            (&raw mut code).cast(),
            size_of::<i64>(),
        );
        send(
            listener,
            OutputEvent::Stopped(StopReason::from_code(code as i32)),
        );
    }
}

unsafe extern "C" fn on_reconnect(listener: *mut c_void, _: *mut obs_sys::calldata_t) {
    // SAFETY: `new` connected this with a listener.
    unsafe { send(listener, OutputEvent::Reconnecting) }
}

unsafe extern "C" fn on_reconnected(listener: *mut c_void, _: *mut obs_sys::calldata_t) {
    // SAFETY: `new` connected this with a listener.
    unsafe { send(listener, OutputEvent::Reconnected) }
}
