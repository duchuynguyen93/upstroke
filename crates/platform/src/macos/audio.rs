//! Read-only CoreAudio queries.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    kAudioDevicePropertyDeviceIsRunningSomewhere, kAudioDevicePropertyLatency,
    kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertySafetyOffset,
    kAudioDevicePropertyStreams, kAudioDevicePropertyTransportType,
    kAudioDeviceTransportTypeAggregate, kAudioDeviceTransportTypeAirPlay,
    kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE,
    kAudioDeviceTransportTypeBuiltIn, kAudioDeviceTransportTypeDisplayPort,
    kAudioDeviceTransportTypeFireWire, kAudioDeviceTransportTypeHDMI, kAudioDeviceTransportTypePCI,
    kAudioDeviceTransportTypeThunderbolt, kAudioDeviceTransportTypeUSB,
    kAudioDeviceTransportTypeVirtual, kAudioHardwarePropertyDefaultInputDevice,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyTranslateUIDToDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, kAudioStreamPropertyLatency,
};
use objc2_core_foundation::CFString;

use crate::{OutputFacts, Transport};

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;
const GLOBAL: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal;
const OUTPUT: AudioObjectPropertyScope = kAudioObjectPropertyScopeOutput;

fn address(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// A fixed-size numeric property.
fn get<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Option<T> {
    let address = address(selector, scope);
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    // SAFETY: the address and size are valid and `value` has room for `size` bytes; `T` is only
    // ever a number, so any bytes written are a valid value.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

fn default_device(selector: AudioObjectPropertySelector) -> Option<AudioObjectID> {
    get::<AudioObjectID>(SYSTEM, selector, GLOBAL).filter(|id| *id != 0)
}

fn device_by_uid(uid: &str) -> Option<AudioObjectID> {
    let uid = CFString::from_str(uid);
    let qualifier: *const CFString = &raw const *uid;
    let address = address(kAudioHardwarePropertyTranslateUIDToDevice, GLOBAL);
    let mut device: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: the qualifier is a pointer to a live CFString reference, as this property expects,
    // and `device` has room for the answer.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM,
            NonNull::from(&address),
            size_of::<*const CFString>() as u32,
            (&raw const qualifier).cast::<c_void>(),
            NonNull::from(&mut size),
            NonNull::from(&mut device).cast(),
        )
    };
    (status == 0 && device != 0).then_some(device)
}

fn first_output_stream(device: AudioObjectID) -> Option<AudioObjectID> {
    let address = address(kAudioDevicePropertyStreams, OUTPUT);
    let mut size = 0u32;
    // SAFETY: valid address and out pointer.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            device,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    };
    let count = size as usize / size_of::<AudioObjectID>();
    if status != 0 || count == 0 {
        return None;
    }
    let mut streams: Vec<AudioObjectID> = vec![0; count];
    let data = NonNull::new(streams.as_mut_ptr())?;
    // SAFETY: `streams` holds `size` bytes.
    let status = unsafe {
        AudioObjectGetPropertyData(
            device,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            data.cast(),
        )
    };
    (status == 0).then(|| streams[0])
}

fn transport(raw: u32) -> Transport {
    // Constant names are CoreAudio's.
    #[expect(non_upper_case_globals, reason = "CoreAudio constant names")]
    match raw {
        kAudioDeviceTransportTypeBuiltIn => Transport::BuiltIn,
        kAudioDeviceTransportTypeUSB
        | kAudioDeviceTransportTypeHDMI
        | kAudioDeviceTransportTypeDisplayPort
        | kAudioDeviceTransportTypeFireWire
        | kAudioDeviceTransportTypeThunderbolt
        | kAudioDeviceTransportTypePCI => Transport::Wired,
        kAudioDeviceTransportTypeBluetooth | kAudioDeviceTransportTypeBluetoothLE => {
            Transport::Bluetooth
        }
        kAudioDeviceTransportTypeAirPlay => Transport::AirPlay,
        kAudioDeviceTransportTypeVirtual | kAudioDeviceTransportTypeAggregate => Transport::Virtual,
        _ => Transport::Unknown,
    }
}

fn hardware_ms(device: AudioObjectID) -> Option<f32> {
    let frames = |object, selector, scope| get::<u32>(object, selector, scope);
    let latency = frames(device, kAudioDevicePropertyLatency, OUTPUT)?;
    let safety = frames(device, kAudioDevicePropertySafetyOffset, OUTPUT)?;
    let stream = first_output_stream(device)
        .and_then(|s| frames(s, kAudioStreamPropertyLatency, GLOBAL))
        .unwrap_or(0);
    let rate =
        get::<f64>(device, kAudioDevicePropertyNominalSampleRate, GLOBAL).filter(|r| *r > 0.0)?;
    let total = u64::from(latency) + u64::from(safety) + u64::from(stream);
    Some((total as f64 / rate * 1000.0) as f32)
}

pub fn output_facts(uid: Option<&str>) -> OutputFacts {
    // A missing device plays on the default one, so report that.
    let device = uid
        .and_then(device_by_uid)
        .or_else(|| default_device(kAudioHardwarePropertyDefaultOutputDevice));
    let Some(device) = device else {
        return OutputFacts::default();
    };
    OutputFacts {
        transport: get::<u32>(device, kAudioDevicePropertyTransportType, GLOBAL)
            .map_or(Transport::Unknown, transport),
        hardware_ms: hardware_ms(device),
    }
}

pub fn microphone_in_use() -> bool {
    let input = default_device(kAudioHardwarePropertyDefaultInputDevice);
    // A headset that is one device for both directions is "running" because of our own output.
    if input == default_device(kAudioHardwarePropertyDefaultOutputDevice) {
        return false;
    }
    input
        .and_then(|d| get::<u32>(d, kAudioDevicePropertyDeviceIsRunningSomewhere, GLOBAL))
        .is_some_and(|running| running != 0)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::print_stdout, reason = "the device test reports what it saw")]

    use super::*;

    #[test]
    #[ignore = "reads the real audio devices"]
    fn reads_the_default_device() {
        let facts = output_facts(None);
        println!("{facts:?} microphone_in_use={}", microphone_in_use());
        assert!(facts.hardware_ms.is_some());
        // This Mac's speakers; the public function would hide a failed lookup behind the default.
        let speakers = device_by_uid("BuiltInSpeakerDevice");
        assert!(speakers.is_some());
        assert_eq!(device_by_uid("no such device"), None);
        let by_id = crate::output_facts(Some("coreaudio:BuiltInSpeakerDevice"));
        println!(
            "speakers {speakers:?}, default {:?}, {by_id:?}",
            default_device(kAudioHardwarePropertyDefaultOutputDevice)
        );
        assert_eq!(by_id.transport, Transport::BuiltIn);
    }
}
