use std::{ptr::NonNull, sync::Arc};

use block2::RcBlock;
use objc2::{
    AnyThread,
    rc::Retained,
    runtime::{AnyClass, Bool},
};
use objc2_avf_audio::{AVAudioApplication, AVAudioEngine, AVAudioPCMBuffer, AVAudioTime};
use objc2_foundation::{NSBundle, NSError, NSLocale, NSString, ns_string};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};
use track_platform::Speech;

pub(crate) fn available() -> bool {
    let key = ns_string!("NSSpeechRecognitionUsageDescription");
    NSBundle::mainBundle().objectForInfoDictionaryKey(key).is_some()
}

pub fn speech_languages() -> Vec<(String, String)> {
    if !available() {
        return Vec::new();
    }
    let english = NSLocale::localeWithLocaleIdentifier(ns_string!("en"));
    let mut languages: Vec<_> = unsafe { SFSpeechRecognizer::supportedLocales() }
        .iter()
        .map(|locale| {
            let id = locale.localeIdentifier();
            let name = english.localizedStringForLocaleIdentifier(&id);
            (id.to_string(), name.to_string())
        })
        .collect();
    languages.sort_by(|a, b| a.1.cmp(&b.1));
    languages
}

pub fn ask_to_listen(on_answer: impl Fn(bool) + Send + 'static) {
    let on_answer = Arc::new(on_answer);
    let answer = RcBlock::new(move |status| {
        let allowed = status == SFSpeechRecognizerAuthorizationStatus::Authorized;
        if !allowed || AnyClass::get(c"AVAudioApplication").is_none() {
            return on_answer(allowed);
        }
        let on_answer = on_answer.clone();
        let microphone = RcBlock::new(move |allowed: Bool| on_answer(allowed.as_bool()));
        unsafe { AVAudioApplication::requestRecordPermissionWithCompletionHandler(&microphone) };
    });
    unsafe { SFSpeechRecognizer::requestAuthorization(&answer) };
}

pub struct Dictation {
    engine: Retained<AVAudioEngine>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    _recognizer: Retained<SFSpeechRecognizer>,
}

impl Dictation {
    pub fn start(
        language: Option<&str>,
        online: bool,
        on_speech: impl Fn(Speech) + Send + 'static,
    ) -> Result<Self, String> {
        let locale = match language {
            Some(id) => NSLocale::localeWithLocaleIdentifier(&NSString::from_str(id)),
            None => NSLocale::currentLocale(),
        };
        let recognizer = unsafe {
            SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
                .ok_or("macOS cannot recognize this language. Choose another in Settings.")?
        };
        let on_device = unsafe { recognizer.supportsOnDeviceRecognition() };
        if !on_device && !online {
            return Err("This Mac cannot recognize this language by itself. In Settings, choose \
                        another language or allow Apple's servers."
                .into());
        }
        if !unsafe { recognizer.isAvailable() } {
            return Err("Speech recognition is not available right now.".into());
        }
        unsafe {
            let request = SFSpeechAudioBufferRecognitionRequest::new();
            request.setShouldReportPartialResults(true);
            request.setRequiresOnDeviceRecognition(on_device);
            let engine = AVAudioEngine::new();
            let input = engine.inputNode();
            let format = input.outputFormatForBus(0);
            if format.channelCount() == 0 || format.sampleRate() == 0.0 {
                return Err("No microphone found.".into());
            }
            let sink = request.clone();
            let tap =
                RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
                    sink.appendAudioPCMBuffer(buffer.as_ref());
                });
            input.installTapOnBus_bufferSize_format_block(
                0,
                1024,
                Some(&format),
                RcBlock::as_ptr(&tap),
            );
            engine.prepare();
            engine.startAndReturnError().map_err(|error| {
                format!("Could not use the microphone: {}", error.localizedDescription())
            })?;
            let transcript = std::cell::RefCell::new(Transcript::default());
            let handler =
                RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                    if let Some(result) = result.as_ref() {
                        let text = result.bestTranscription().formattedString().to_string();
                        let settled = result.speechRecognitionMetadata().is_some();
                        on_speech(Speech::Heard(transcript.borrow_mut().hear(&text, settled)));
                        if result.isFinal() {
                            on_speech(Speech::Finished);
                        }
                    } else if let Some(error) = error.as_ref() {
                        on_speech(Speech::Failed(error.localizedDescription().to_string()));
                    }
                });
            let task = recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler);
            Ok(Self { engine, request, task, _recognizer: recognizer })
        }
    }
}

impl Drop for Dictation {
    fn drop(&mut self) {
        unsafe {
            self.engine.stop();
            self.engine.inputNode().removeTapOnBus(0);
            self.request.endAudio();
            self.task.cancel();
        }
    }
}

#[derive(Default)]
struct Transcript {
    settled: String,
}

impl Transcript {
    fn hear(&mut self, text: &str, settled: bool) -> String {
        let all = if self.settled.is_empty() || text.starts_with(&self.settled) {
            text.to_owned()
        } else {
            format!("{} {text}", self.settled).trim_end().to_owned()
        };
        if settled {
            self.settled.clone_from(&all);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_does_not_lose_what_was_said_before() {
        let mut transcript = Transcript::default();
        assert_eq!(transcript.hear("draw a", false), "draw a");
        assert_eq!(transcript.hear("draw a box", true), "draw a box");
        assert_eq!(transcript.hear("then", false), "draw a box then");
        assert_eq!(transcript.hear("then stop", true), "draw a box then stop");
        assert_eq!(transcript.hear("draw a box then stop now", false), "draw a box then stop now");
    }
}
