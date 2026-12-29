// event_limit
// Integration test for the maximum number of events, all measured at the same time
// XcpEvent::XCP_MAX_EVENTS and OPTION_DAQ_EVENT_COUNT in xcplib_cfg/xcplib_rust_cfg.h must be equal
// OPTION_DAQ_MEM_SIZE must be large enough for a DAQ list with one signal for each event
// Uses the test XCP client crate xcp_test_client

// cargo test --test test_event_limit -- --nocapture

use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use xcp_lite::registry::*;
use xcp_lite::*;
use xcp_test_client::*;

const PORT: u16 = 5557; // Not the port of the other tests
const APP_NAME: &str = "test_event_limit";

//-----------------------------------------------------------------------------
// DAQ decoder, stores the last value and the packet count of each DAQ list

#[derive(Default)]
struct Decoder {
    values: BTreeMap<u16, (u32, usize)>,
}

impl XcpDaqDecoder for Decoder {
    fn start(&mut self, _odt_entries: Vec<Vec<OdtEntry>>, _timestamp: u64) {}
    fn set_daq_properties(&mut self, _timestamp_resolution: u64, daq_header_size: u8) {
        assert_eq!(daq_header_size, 4);
    }
    // ODT number, fill, DAQ list number (u16), timestamp (u32), data
    fn decode(&mut self, _lost: u32, buf: &[u8]) {
        let daq = u16::from_le_bytes([buf[2], buf[3]]);
        let value = u32::from_le_bytes(buf[8..12].try_into().unwrap());
        let count = self.values.get(&daq).map_or(0, |v| v.1);
        self.values.insert(daq, (value, count + 1));
    }
}

struct TextDecoder;
impl XcpTextDecoder for TextDecoder {}

//-----------------------------------------------------------------------------

// The value measured with an event
fn event_value(id: u16) -> u32 {
    0xA5A5_0000 | id as u32
}

#[tokio::test]
async fn test_event_limit() {
    let xcp = Xcp::init(APP_NAME, "EPK1.0.0", 2)
        .start_server(XcpTransportLayer::Udp, [127, 0, 0, 1], PORT, 1024 * 256)
        .unwrap();

    // Create the maximum number of events, each with its own measurement value
    let events: Vec<XcpEvent> = (0..XcpEvent::XCP_MAX_EVENTS)
        .map(|i| {
            let event = xcp.create_event(Box::leak(format!("event_{i}").into_boxed_str()));
            assert_eq!(event.get_id(), i);
            registry::get_lock()
                .as_mut()
                .unwrap()
                .instance_list
                .add_instance(
                    format!("value_{i}"),
                    McDimType::new(McValueType::Ulong, 1, 1),
                    McSupportData::new(McObjectType::Measurement),
                    McAddress::new_event_dyn(0, i, 0),
                )
                .unwrap();
            event
        })
        .collect();
    xcp.finalize_registry().unwrap();

    // Trigger all events cyclic
    let stop = Arc::new(AtomicBool::new(false));
    let task = thread::spawn({
        let stop = stop.clone();
        move || {
            while !stop.load(Ordering::Relaxed) {
                for event in &events {
                    let value = event_value(event.get_id()).to_le_bytes();
                    unsafe { event.trigger_ext(value.as_ptr()) };
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    });

    // Measure all events
    let ids = 0..XcpEvent::XCP_MAX_EVENTS;
    let decoder = Arc::new(Mutex::new(Decoder::default()));
    let mut client = XcpClient::new(false, ([127, 0, 0, 1], PORT).into(), ([0, 0, 0, 0], 0).into());
    client.connect(0, Arc::clone(&decoder), TextDecoder).await.unwrap();
    let mut reg = Registry::new();
    let a2l_path = std::path::PathBuf::from(format!("upload_{APP_NAME}.a2l"));
    client.upload_a2l_into_registry(&a2l_path, &mut reg).await.unwrap();
    assert_eq!(reg.event_list.len(), XcpEvent::XCP_MAX_EVENTS as usize);
    client.set_registry(reg);
    for id in ids.clone() {
        client.create_measurement_object(&format!("value_{id}")).expect("measurement not found");
    }
    client.start_measurement().await.expect("start of the measurement failed");
    tokio::time::sleep(Duration::from_millis(500)).await;
    client.stop_measurement().await.unwrap();
    client.disconnect().await.unwrap();

    stop.store(true, Ordering::Relaxed);
    task.join().unwrap();
    xcp.stop_server();

    // The DAQ lists are sorted by event id, so the DAQ list number is the event id
    let decoder = decoder.lock();
    for id in ids {
        let (value, count) = decoder.values.get(&id).copied().unwrap_or_default();
        assert!(count > 10, "event {id}: only {count} measurements");
        assert_eq!(value, event_value(id), "event {id}: wrong value");
    }
}
