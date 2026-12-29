// xcp-lite - point cloud demo
// Visualize a dynamic list of 3D points in CANape

use anyhow::Result;
#[allow(unused_imports)]
use log::{debug, error, info, trace, warn};
use std::{
    f64::consts::PI,
    thread,
    time::{Duration, Instant},
};

use xcp_lite::registry::*;
use xcp_lite::*;
// The CDR IDL generator of the serialized point cloud, a crate of this example
use xcp_idl_generator::prelude::*;

//-----------------------------------------------------------------------------
// Parameters

const APP_NAME: &str = "point_cloud_demo";

const XCP_QUEUE_SIZE: u32 = 1024 * 64; // 64kB
const MAINLOOP_CYCLE_TIME: u32 = 10000; // 10ms

//-----------------------------------------------------------------------------
// Serialized capture (CANape VLSD)

/// Capture the CDR serialized value of a variable into the capture buffer of the given daq event
/// Register the given metadata once
/// This includes the serialization schema as annotation text of the variable (CANape VLSD, variable length signal description)
macro_rules! daq_serialize {
    // name, event, comment
    ( $id:ident, $daq_event:expr, $comment:expr) => {{
        static DAQ_OFFSET__: std::sync::atomic::AtomicI16 = std::sync::atomic::AtomicI16::new(-32768);
        let byte_offset;
        match DAQ_OFFSET__.compare_exchange(-32768, 0, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed) {
            Ok(_) => {
                let annotation = GeneratorCollection::generate(&IDL::CDR, &$id.description()).unwrap();
                let mc_support_data = McSupportData::new(McObjectType::Measurement).set_comment($comment);
                byte_offset = $daq_event.add_capture(
                    stringify!($id),
                    std::mem::size_of_val(&$id),
                    McValueType::new_blob(annotation, $daq_event.buffer.len().try_into().expect("buffer too large")), // max size: the buffer
                    1,
                    1,
                    mc_support_data,
                );
                DAQ_OFFSET__.store(byte_offset, std::sync::atomic::Ordering::Relaxed);
            }
            Err(offset) => byte_offset = offset,
        };
        let v = cdr::serialize::<_, _, cdr::CdrBe>(&$id, cdr::Infinite).unwrap();
        $daq_event.capture(&v, byte_offset);
    }};
}

//-----------------------------------------------------------------------------
// Command line arguments (shared parser, see examples/common)

use example_common::ExampleArgs;

//-----------------------------------------------------------------------------
// Parameters

const MAX_POINT_COUNT: usize = 20;
const AMPL: f64 = 10.0;
const PERIOD: f64 = 10.0;

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, McRegisterType)]
struct Params {
    #[characteristic(unit = "s", min = 0.001, max = 10)]
    period_x: f64,

    #[characteristic(unit = "m", min = 0.001, max = 100)]
    ampl_x: f64,

    #[characteristic(unit = "PI", min = 0.0, max = 1.0)]
    phi_x: f64,

    #[characteristic(unit = "s", min = 0.001, max = 10)]
    period_y: f64,

    #[characteristic(unit = "m", min = 0.001, max = 100)]
    ampl_y: f64,

    #[characteristic(unit = "PI", min = 0.0, max = 2.0)]
    phi_y: f64,

    #[characteristic(min = 1, max = 500)]
    point_count: u32,
}

const PARAMS_DEFAULT: Params = Params {
    period_x: PERIOD / 2.0,
    ampl_x: AMPL,
    phi_x: 0.0,
    period_y: PERIOD / 4.0,
    ampl_y: AMPL,
    phi_y: 0.0,
    point_count: MAX_POINT_COUNT as u32,
};

// Create a static cell for the calibration parameters
static PARAMS: std::sync::OnceLock<CalCell<Params>> = std::sync::OnceLock::new();

//---------------------------------------------------------------------------------------

#[derive(Debug, serde::Serialize, IdlGenerator)]
struct Point {
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Debug, serde::Serialize, IdlGenerator)]
struct PointCloud {
    points: Vec<Point>,
}

fn create_point_cloud() -> PointCloud {
    let params = PARAMS.get().unwrap().clone_calseg();
    let params = params.read_lock();
    let mut point_cloud = PointCloud {
        points: Vec::with_capacity(MAX_POINT_COUNT),
    };

    for _ in 0..params.point_count {
        point_cloud.points.push(Point { x: 0.0, y: 0.0, z: 0.0 });
    }
    calculate_point_cloud(&mut point_cloud, 0.0, 0.0, 0.0);
    point_cloud
}

fn calculate_point_cloud(point_cloud: &mut PointCloud, t: f64, phi: f64, h: f64) {
    let params = PARAMS.get().unwrap().clone_calseg();
    let params = params.read_lock();

    for (i, p) in point_cloud.points.iter_mut().enumerate() {
        let a_x: f64 = params.ampl_x;
        let a_y: f64 = params.ampl_y;
        let omega_x = 2.0 * PI / params.period_x;
        let omega_y = 2.0 * PI / params.period_y;
        let phi_x = 2.0 * PI / MAX_POINT_COUNT as f64 * i as f64 + phi;
        let phi_y = 2.0 * PI / MAX_POINT_COUNT as f64 * i as f64 + phi;

        p.x = (a_x * (omega_x * t + phi_x).cos()) as f32;
        p.y = (a_y * (omega_y * t + phi_y).sin()) as f32;
        //p.z = (h + (i as f64 * 0.05)) as f32;
        p.z = h as f32;
    }
}

//---------------------------------------------------------------------------------------

fn main() -> Result<()> {
    println!("point cloud demo");

    // Args
    let args = ExampleArgs::parse();
    args.init_logging();

    // XCP: Initialize the XCP server
    let app_name = args.app_name(APP_NAME);
    let app_revision = build_info::format!("{}", $.timestamp);
    let _ = Xcp::init(app_name, app_revision, args.log_level).start_server(
        if args.tcp { XcpTransportLayer::Tcp } else { XcpTransportLayer::Udp },
        args.bind.octets(),
        args.port,
        XCP_QUEUE_SIZE,
    )?;

    // XCP: Select flattened or typedef A2L representation (--flatten)
    Xcp::get().set_registry_mode(args.flatten, false);

    // XCP: Get the calibration parameter set and register all struct fields (with meta data from annotations) in the A2L registry
    let params = PARAMS.get_or_init(|| CalCell::new("point_cloud_params", &PARAMS_DEFAULT)).clone_calseg();
    params.register();

    let mut point_cloud = create_point_cloud();
    let mut counter: u64 = 0;
    let mut phi = 0.0;
    let mut h = 0.0;
    let start_time = Instant::now();
    let mut time = 0.0;
    info!("Created point cloud: MAX_POINT_COUNT = {}, size = {} bytes", MAX_POINT_COUNT, MAX_POINT_COUNT * 12 + 8);

    // XCP: Create a measurement variables and event with capture buffer for the point cloud
    let mut event_point_cloud = daq_create_event!("point_cloud", MAX_POINT_COUNT * 12 + 8);
    daq_register!(counter, event_point_cloud);
    daq_register!(phi, event_point_cloud);
    daq_register!(h, event_point_cloud);
    daq_register!(time, event_point_cloud);

    let mut point_count = params.read_lock().point_count;
    loop {
        thread::sleep(Duration::from_micros(MAINLOOP_CYCLE_TIME as u64));
        time = start_time.elapsed().as_micros() as f64 * 0.000001; // s

        counter += 1;
        if counter > 256 {
            counter = 0;
        }

        phi += 2.0 * PI / MAX_POINT_COUNT as f64 * 0.001;
        if phi > 2.0 * PI / MAX_POINT_COUNT as f64 {
            phi = 0.0;
        }
        h += 0.01;
        if h > 20.0 {
            h = 0.0;
        }
        calculate_point_cloud(&mut point_cloud, time, phi, h);

        // Serialize point_cloud into the event capture buffer
        daq_serialize!(point_cloud, event_point_cloud, "point cloud demo");

        // Trigger the measurement event
        event_point_cloud.trigger();

        // Simply recreate the point cloud, when the number of points has changed
        let new_point_count = params.read_lock().point_count;
        if new_point_count != point_count {
            point_count = new_point_count;
            point_cloud = create_point_cloud();
        }
    }
    // Ok(())
}
