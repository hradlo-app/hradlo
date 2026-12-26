# Locomotives and wagons

## Several locomotives in one train

You can couple other locomotives to a locomotive. To do this, click "…" in its row and then "Edit
the locomotive". The first locomotive then leads the train. You take over, drive, stop and release
all of them together. This applies to control by hand and to timetables. Each coupled locomotive has
these settings:

- **turned round**: The locomotive points in the opposite direction to the first one.
- **speed in percent**: The locomotive is slower or faster than the first one.
- **same functions**: The locomotive uses the same functions as the first one.

You cannot drive a coupled locomotive alone. If the command station gives one of them to a different
throttle, the full train stops and Hradlo releases it. You can change the coupling only while nobody
controls the train. Hradlo does not change the decoders. Thus the coupling works with each command
station.

![Settings of a locomotive: name, icon, functions and a coupled locomotive](../images/en/vehicle.webp)

## Wagons with a decoder

To add a wagon, for example a wagon with lights, click "Add" above the list. A wagon has a name, an
address, an icon and names of functions. You cannot drive a wagon. Its row is below the
locomotives. It has buttons for a maximum of three functions with a name. To see all functions,
click "…" and then "Functions". A [rule](rules.md) can also use these functions. You can also
program the decoder of the wagon.

In "Goes with the locomotive", select the locomotive that pulls the wagon. The ticked functions are
on while you or a timetable control this locomotive. The wagon has no effect on the train. If the
command station loses the wagon, the train continues. An ECoS controls only the decoders in its own
list.

![Settings of a wagon with a decoder](../images/en/wagon.webp)

## Measuring the speed

Hradlo can measure the real speed of a locomotive:

1. Click "…" in the row of the locomotive and then "Speed and stopping".
2. Click "Measure the speed…".
3. Click a destination on the plan. The way must include a line without switches.
4. Measure the lengths of the sections with a tape and enter them. The result is only as accurate as
   these lengths.
5. Select the highest speed and start the measurement. Stay near the locomotive.

The locomotive goes there and back several times. Each ride is faster, up to the highest speed. All
safeguards apply, as for a normal train. If you click "End the measuring", the locomotive completes
its ride and stops. Results above the station speed can be a few percent too low, because the
locomotive accelerates on the measured section.

After the measurement, the throttle shows the speed of the real train in km/h. It uses the scale
that you select there. Without a scale, it shows cm/s. If you [send a train to a
track](automatic-operation.md#sending-a-train-to-a-track) at a different speed, Hradlo calculates
the new stopping time from the measured speeds.

## Stopping at the right place

After the measurement, Hradlo asks you where the locomotive stopped:

1. Enter the distance from the start of the track to the front of the locomotive.
2. Enter the necessary distance between the locomotive and the end of the track.
3. Click "Compute the times". Hradlo shows the old times and the new times of the timetable.
4. Tick the times that you want to change. Then click "Use the ticked times".
5. Look at the first ride with the new times.

For this function, enter the lengths of the tracks in the editor of the plan.

## Hours and cleaning

"Service" is above the list of locomotives. It shows the hours of each locomotive, in total and
since you cleaned its wheels. After the selected number of hours, the button becomes yellow. It then
shows how many locomotives need service. The initial number is 10 hours, and 0 means never. After
you clean the wheels, click "Cleaned". The simulator counts its own hours.
