# Locomotives and wagons

## Add a locomotive

1. Click "+" above the list of locomotives.
2. Enter the name and the DCC address.
3. Click "Save".

If you do not know the address, let Hradlo read it:

1. Stop all trains.
2. Put only the new locomotive on the programming track.
3. Click "Read the decoder". Hradlo fills in the address.

If a locomotive in the list has the same address, Hradlo tells you its name. This function needs a
command station that returns the values.

## Locomotives of a Märklin Central Station

A Central Station 2 or 3 can send its list of locomotives:

1. Click "+" above the list of locomotives.
2. Click "Read from the command station".
3. Choose the locomotive. Hradlo fills in the name, the decoder and the address.
4. Click "Save".

You can also choose the decoder DCC, Motorola or mfx yourself. The address of an mfx locomotive is
the number that the Central Station gave it (SID). Motorola locomotives have only functions F0 to
F4. Hradlo can program only DCC decoders.

## Train number

A locomotive can have the number of its train, for example "Os 3712":

1. Click "…" in the row of the locomotive and then "Edit the locomotive".
2. Fill in "Train number".
3. Click "Save".

The plan and the departure board then show this number instead of the name. The list of locomotives
and the throttle show the name and the number. Messages use the name of the locomotive.

## Speeds and stopping times

Each locomotive has its own speeds and stopping times. Its timetable and "Send…" use them.

1. Click "…" in the row of the locomotive and then "Edit the locomotive".
2. In the tab "Driving", set the speed in stations and the speed on the line.
3. In "Stopping times", enter the seconds from the entry into the track to the stop.
4. Click "Save".

A track can have a different time from the left and from the right. If you change the speed in
stations, Hradlo calculates the times again. Without a [measured speed](#measuring-the-speed), this
is only an estimate. To keep the old times, click "Keep the original times".

Plans from older versions have these values in the timetables. Hradlo moves them to the locomotives.
If a timetable had two times for the same track and side, Hradlo uses the shorter time and tells
you. Then select the correct time in "Edit the locomotive".

![The tab "Driving": speeds and stopping times](../images/en/driving.webp)

## Details of the model

Hradlo can keep notes about the model: class and number, operator, epoch, manufacturer, catalog
number and a note. They have no influence on trains.

1. Click "…" in the row of the locomotive and then "Edit the locomotive".
2. Click the tab "Model" and fill in what you want to keep.
3. Click "Save".

## Where a locomotive stands

A sensor reports that a track is occupied. It does not report which locomotive is there. Thus tell
Hradlo where the locomotive stands:

1. Click "…" in the row of the locomotive and then "Where it stands…".
2. Click the track on the plan.

The plan then shows the name of the locomotive on this track. When you drive the locomotive by hand,
the name moves with it to the next sections. It also moves to a turntable with a sensor.

You do not have to do this for a train on the home track of its timetable. During automatic
operation, Hradlo knows the position of each train.

A question mark after the name means that Hradlo is not sure. These are examples:

- Two locomotives moved next to the same section at the same time.
- The sensor does not see the locomotive for more than 4 seconds.
- Hradlo was closed, and the locomotive possibly has a different position now.

To correct the position, do the two steps again. If you removed the locomotive from the layout,
click "Not on the layout" instead of the track.

In the simulator, these steps move the locomotive itself. "Not on the layout" removes it, and its
track becomes free. To put it back, click a free track. First stop the locomotive.

The name is only for your information. Train routes and automatic operation use the sensors.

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

![Settings of a locomotive: name, address, icon and a coupled locomotive](../images/en/vehicle.webp)

## Wagons with a decoder

To add a wagon, for example a wagon with lights, click "+" above the list. In "Kind", select "Wagon
with a decoder". A wagon has a name, an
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
4. Measure the lengths of the tracks with a tape and enter them. The result is only as accurate as
   these lengths.
5. Select the highest speed and start the measurement. Stay near the locomotive.

The locomotive goes there and back several times. Each ride is faster, up to the highest speed. All
safeguards apply, as for a normal train. If you click "End the measuring", the locomotive completes
its ride and stops. Results above the station speed can be a few percent too low, because the
locomotive accelerates on the measured section.

After the measurement, the throttle shows the speed of the real train in km/h. It uses the
[scale of the layout](layout-plan.md#scale-of-the-layout). Without a scale, it shows cm/s. If you change
the [speed in stations](#speeds-and-stopping-times), Hradlo calculates the new stopping times from
the measured speeds.

## Stopping at the right place

After the measurement, Hradlo asks you where the locomotive stopped:

1. Enter the distance from the start of the track to the front of the locomotive.
2. Enter the necessary distance between the locomotive and the end of the track.
3. Click "Compute the times". Hradlo shows the old times and the new times.
4. Tick the times that you want to change. Then click "Use the ticked times".
5. Look at the first ride with the new times.

For this function, enter the lengths of the tracks in the editor of the plan.

## Hours and cleaning

To see the hours of a locomotive, click "…" in its row and then "Edit the locomotive". The tab
"Maintenance" shows them in total and since you cleaned the wheels. After the selected number of hours,
the list shows "clean the wheels" next to the name. The initial number is 10 hours for all
locomotives, and 0 means never. After you clean the wheels, click "Cleaned". The simulator counts its own hours.

## Entries about maintenance

Hradlo can keep a list of the work on a locomotive, for example oil or new traction tires:

1. Click "…" in the row of the locomotive and then "Edit the locomotive".
2. In the tab "Maintenance", write what was done.
3. Click "Add entry". Hradlo adds the date and the hours.

To remove an entry, click "Delete" and then "Really delete?". The simulator keeps its own entries.
