# Command stations

Select the type and the address of the command station on the start screen. The column `--system` is
for the [command line](development.md#running-from-the-source).

| `--system` | Command station | Address | Number of a sensor in the plan |
|---|---|---|---|
| `loconet` | LocoNet over the network, LbServer | host, port 5550 | LocoNet sensor |
| `loconet-tcp` | LocoNet over the network, binary | host, port 5550 | LocoNet sensor |
| `loconet-usb` | LocoBuffer, PR3, PR4, DCS 52/210+/240 | serial port | LocoNet sensor |
| `z21` | Roco and Fleischmann Z21, others with the same protocol (DR5000, YaMoRC) | host, port 21105 | R-Bus input (module 1 = 1–8, module 2 = 9–16) or LocoNet sensor |
| `xpressnet` | Lenz 23151 over the network | host, port 5550 | module address × 8 + input |
| `xpressnet-usb` | Lenz LI-USB, 23151, LI101F | serial port | module address × 8 + input |
| `dcc-ex` | DCC-EX and DCC++ over the network | host, port 2560 | sensor set in DCC-EX |
| `dcc-ex-usb` | DCC-EX and DCC++ over USB | serial port | sensor set in DCC-EX |
| `nce` | NCE Power Pro, Power Cab, USB interface | serial port | (AIU number − 1) × 16 + input |
| `ecos` | ESU ECoS, Märklin Central Station 1 | host, port 15471 | (S88 module − 1) × 16 + input |
| `marklin` | Märklin Central Station 2 and 3 | host, port 15731 | S88 contact in the station |

**We tested only `loconet` on a real layout.** The test included switches, signals, trains,
automatic operation and one locomotive on the programming track. We tested the other systems only
with imitations. A user reported that `xpressnet` works with a Lenz command station on a small test
track with three sections.

After the connection:

1. Compare the sections on the panel with the layout.
2. Try one switch and one locomotive.
3. Then start the trains.

If all switches move to the wrong side, open the editor of the plan. Tick "Swap straight and
diverging for all switches and signals". Not all manufacturers use the same output for straight.
LocoNet does not need this setting. For one switch, see [Layout plan](guide/layout-plan.md).

You can use functions F9 to F28 with all systems. We tested them only in the simulator. XpressNet
stations need version 3.6 for F13 to F28. Some older NCE stations also do not have these functions.

NCE and Märklin stations do not report the state of the track power. Turn the power on one time with
the button in the header. Until then, Hradlo does not know the state. NCE has no command to stop all
trains. Thus Stop turns the track power off there.

With a Märklin Central Station 2 or 3, Hradlo controls DCC, Motorola and mfx locomotives. It can
also read the list of locomotives from the command station, see [Locomotives](guide/locomotives.md).
Hradlo does not support Selectrix locomotives. We tested all of this only with an imitation.

If the switches and signals have Motorola decoders, open the editor of the plan. Tick "Switches and
signals have Motorola decoders". Without the tick, Hradlo sends DCC commands.

Hradlo sends its model time to DCC-EX every minute of the model time. DCC-EX then gives it to the
connected throttles and to the decoders on the track. The original DCC++ does not have this function
or its own turntables. For turntables, see [Layout plan](guide/layout-plan.md). We tested the model
time and the turntables only with an imitation of DCC-EX.

Hradlo does not support other systems, for example SPROG, CBUS (MERG), C/MRI, OpenLCB, EasyDCC, TAMS
and Zimo. It also does not support more than one connection at the same time.
