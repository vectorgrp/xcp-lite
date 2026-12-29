# Point Cloud Demo

> See [the examples overview](../README.md) for common build, run and command line instructions.

Use CANape to visualize a point cloud 

The point cloud is captured CDR serialized as a variable length signal (VLSD). The IDL schema in the A2L file comes from the example's own generator, `xcp_idl_generator` (a derive `IdlGenerator`), and the capture from its macro `daq_serialize!` in `src/main.rs`; both are part of this example, not of `xcp_lite`.

![CANape](CANape.png)

  
