# Occupancy sensors

After the connection, Hradlo asks the LocoNet detectors for their state, one after the other. This
takes from two seconds to some tens of seconds. During this time, the plan is gray, because Hradlo
does not know the state of the layout. A message above the plan shows how many sensors answered and
which sensors are missing.

Hradlo asks again until all sensors of the plan answer. If a sensor does not answer, you see it in a
bar above the plan and in the notices. If the state of a section is not known, Hradlo uses the
section as occupied. No route goes there, and its switches move only after you confirm this.

Some detectors answer only for occupied sections. They report all sections after the message that
turns the track power on. They do this also when the power is already on. Thus Hradlo sends this
message to a LocoNet command station immediately after the connection.

If no section reports free after this message, Hradlo turns the track power off for 3 s and then on
again. It does this one time after each connection, and only in these conditions:

- No known train moves.
- No route is set.
- Automatic operation does not run.

If the power is off, or after an emergency stop, Hradlo does not turn the power on.

![The tab Sensors with the state of all sections](../images/en/sensors.webp)
