# Changelog

All notable changes to Rust xcp-lite are documented in this file.


## [V3.0.14]

- Bugfix: events with an id above 63 can be measured. xcplib was configured for 64 events (`OPTION_DAQ_EVENT_COUNT`) while `XcpEvent::XCP_MAX_EVENTS` allowed 1024, so later events were written to the A2L file but the start of a measurement failed with "Parameter out of range". Both limits are now 1000, the maximum xcplib accepts.
- The memory for the DAQ lists (`OPTION_DAQ_MEM_SIZE`) is increased from 8 KB to 32 KB. With 8 KB at most 315 events could be measured at the same time, now all 1000 with one signal each, or fewer events with about 5000 signals.
- xcplib updated from V2.3.4 to V2.5.0: fixes a data race in the clock (timestamps of one thread could go backwards), robust A2L and ELF file upload, unaligned writes, several checks of XCP commands, less cache line sharing in the transmit queue. The new contexts and spans (`OPTION_DAQ_CONTEXT_LIST`) and the experimental VLSD DAQ lists (`OPTION_DAQ_VLSD`) are disabled in `xcplib_rust_cfg.h`.
- A second XCP server on the same UDP port fails to start, before it received part of the commands.
- The submodule `xcplib` refers to the master branch of <https://github.com/vectorgrp/XCPlite>.
- Unused dependencies removed (`anyhow`, `bitflags`, `build-info`, `once_cell`, `static_cell`, `stats_alloc`), `env_logger` is a dev-dependency.
- `xcp_registry` 0.2.3: booleans keep their type when an A2L file is loaded.


## [V3.0.12]

- The registry crate `xcp_registry` and its derive macro crate have moved to their own repository, <https://github.com/RainerZ/xcp-registry>, and are published on crates.io. xcp-lite, the examples and `xcp_test_client` now use `xcp_registry` version 0.2 from crates.io. The folders `xcp_registry` and `xcp_register_type_derive` are removed from this repository.
- The derive macro crate is renamed from `xcp_register_type_derive` to `xcp_registry_derive`. The macros `McRegisterType` and `McRegisterEnum` keep their names and are re-exported by `xcp_registry` as before.
- Crates which used `xcp_registry` by path or as a git dependency from this repository have to depend on `xcp_registry = "0.2"` instead.
- The registry itself has changed between xcp-lite V3.0.11 and `xcp_registry` 0.1.0: errors and warnings instead of panics in the A2L reader and writer, `get_lock()` returns `RegistryGuard`, `load_a2l` and `check_a2l` return `RegistryError`, public types are `#[non_exhaustive]`. See the [changelog of xcp_registry](https://github.com/RainerZ/xcp-registry/blob/main/CHANGELOG.md).
- xcp_lite no longer depends on the derive macro crate directly, it was not used.
- `xcp_registry` 0.2: `McValueType::Blob` carries the maximum size (`Blob { idl, size }`), `daq_serialize!` registers the blob with its buffer size there instead of as x dimension; the A2L file is unchanged. 0.2 also reads `AXIS_PTS`, curves and maps without `MATRIX_DIM`, `BLOB` objects with an `ObjectDescription`, and keeps access qualifiers in an A2L round trip.
- The CDR IDL generator crates `xcp_idl_generator` and `xcp_idl_generator_derive` and the macro `daq_serialize!` move to `point_cloud_demo` (`examples/point_cloud_demo/xcp_idl_generator`, the macro in its `src/main.rs`). `xcp_lite` no longer depends on them and no longer re-exports their prelude (`IdlGenerator`, `GeneratorCollection`, `IDL`, `ctor`, `lazy_static`, ...); an application which used `daq_serialize!` copies both from the example.
- crates.io metadata: valid categories (`automotive`, `embedded`) and at most five keywords, the same as `xcp_registry` and `xcpclient`.
- The crate package holds only what the build needs (`include` in `Cargo.toml`): the Rust sources, `build.rs`, `rustfmt.toml`, the C sources and headers of xcplib with its license, the configuration override, README, CHANGELOG and the licenses; 1.4 MB instead of 17 MB.


## [V3.0.11]

- mc_registry A2l reader: Implemented TabVerb conversion to XCPlite enum unit string format
- mc_registry A2L writer: The IF_DATA XCP (protocol layer, DAQ events) is always written, also without transport layer parameters (`set_xcp_eth_params`, `set_xcp_sxi_params`), then without the `XCP_ON_xxx` transport layer block and with the XCPlite defaults for XCP on Ethernet (`max_cto` 248, `max_dto` 1024). Before, the whole IF_DATA XCP and with it the event list were missing. XCPlite xcpclient uses this for IPv6 servers, the registry addresses are IPv4 only.


## [V3.0.10]

- A2L reader: IF_DATA XCP is always parsed with the XCP 1.4 A2ML specification built into `xcp_registry`; A2L files no longer need to include or contain an A2ML description to be loaded or checked. An A2L file with `/include "XCP_104.aml"` still requires the file next to it.
- A2L reader: the built-in A2ML specification (`aml_ifdata.rs`) is updated to XCP 1.4 (XCP_104.aml) and CANape (CANape.aml): `PACKET_ALIGNMENT` and `OPTIONAL_TL_SUBCMD` of all transport layers, `CAN_ID_GET_DAQ_CLOCK_MULTICAST`, `MEASUREMENT_SPLIT_ALLOWED`, `BUFFER_RESERVE_EVENT`, `CORE_LOAD_EP`, `CPU_LOAD_CONSUMPTION_QUEUE_STIM`, FlexRay `MULTICAST`, CANape `STEPSIZE_W/X/Y` and `CNP_CREATE_INI`. Before, an IF_DATA XCP using any of these (e.g. `OPTIONAL_TL_SUBCMD GET_DAQ_CLOCK_MULTICAST` written by XCPlite with multicast enabled) could not be decoded and its events were missing. Unit tests check that the built-in specification parses IF_DATA identically to XCP_104.aml and CANape.aml.
- A2L reader: non-XCP or unparsable IF_DATA blocks are skipped instead of panicking, a module IF_DATA which can not be decoded with the built-in specification is reported with a warning.
- A2L writer: `Registry::set_a2ml_mode(McA2mlMode)` selects how the A2ML description is written: `Include` (`/include "XCP_104.aml"`, default, unchanged), `Embed` (self-contained A2L file with `/begin A2ML ... /end A2ML`) or `None`.
- `xcp_registry::XCP_104_AML` provides the XCP 1.4 A2ML description (XCP_104.aml) as a string.


## [V3.0.9]

- Bugfix: `McDimType::is_scalar`/`is_array`/`is_matrix` — copy-paste bug caused misclassifying all 1D arrays as scalars.
- Bugfix: EPK string sanitization (spaces, tabs, colons → `_`) is now applied in the xcp-lite registry to match XCPlite behavior; `Xcp::init()` pre-sanitizes before passing to both `XcpInit()` and the registry.
- `McRegisterType` derive macro now handles `syn::Type::Group` wrapping via `unwrap_type_group`, fixing type parsing inside `macro_rules!` contexts (issue #51). Regression test added.
- Added `McXcpProtocolLayer` (`max_cto`, `max_dto`) to the registry; written into A2L XCP IF_DATA.
- A2L files are now written with a UTF-8 BOM.
- A2L writer: unique names for field typedefs of the same name but different type.
- Removed the special treatment of event id 0 as a default event instead of a fixed event
- Switched xcplib submodule to VectorGrp master.


## [V3.0.8]

- Explicit `read_write` qualifier added to measurement (`#[measurement(qualifier = "read_write", ...)]`) fields.
- More idiomatic iterator implementations for `McInstanceList`, `McTypedefList`, `McEventList`, and `McCalibrationSegmentList`.
- Switched xcplib submodule to V2.1.9.


## [V3.0.5]

- Fix xcplib compilation on Linux/GCC with -std=c11
    Added -D_GNU_SOURCE to cc build flags (build.rs)
    GCC on Linux with -std=c11 disables all POSIX/GNU extensions unless explicitly opted in. 
    The following symbols in platform.c require _GNU_SOURCE to be visible:
        - CLOCK_MONOTONIC_RAW, CLOCK_REALTIME  (GNU/Linux clock IDs)
        - clock_gettime, clock_getres          (POSIX.1b realtime clock)
        - nanosleep                            (POSIX.1b sleep)
        - pthread_mutexattr_settype, PTHREAD_MUTEX_RECURSIVE (POSIX.1-2001 mutex attrs)
        - struct timeval, struct ip_mreqn      (socket/network types)
        - gmtime_r                             (POSIX.1-2001 time util)
- Fix A2L writer: `XCP_ON_SXI` IF_DATA block now includes explicit `FRAMING` to enable SYNC mode in CANape.


## [V3.0.3]

- Removed some clippy warnings


## [V3.0.1]

- Support for enum fields of basic types (u8, u16, u32, i8, i16, i32) in the new McRegisterType macro.  
- Deterministic calibration segment registration via the new `linkme` feature (enabled by default).  
- Flattening supports multi-dimensional types using the usual A2L mangling syntax.  
- Moved the xcp-lite binary to examples/all_feature_demo.  
- Switched the XCPlite library configuration to the new XCPlite configuration override concept.  


## [V3.0.0]

- New McRegisterType and McRegisterEnum derive macros replace the old xcp_type_description_derive macro. The new macros supports multi-dimensional types and scalar enums, it has more comprehensive syntax and improved error messages at compile time instead of panicking. All examples have been migrated to the new macros.  

- Separate registry crate.  
- xcpclient tool moved to XCPlite repo, because it is required for RTOS use cases. Specialized xcpclient lib kept for integration tests. 
- Sync with XCPlite changes.  
- Bug-Fixes.  

  

