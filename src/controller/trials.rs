//! What a dispatcher tries first on a new layout before trusting the interlocking with it.

use super::tests::{emptied, Bench};
use super::*;
use crate::plan::{Arrow, Plan};
use crate::routes::Route;
use crate::signals::Command;

fn empty(plan: Plan) -> Bench {
    let mut z = emptied(Bench::on(plan, None));
    z.settle();
    z
}

/// Two routes that need the same switch differently.
#[test]
fn routes_over_one_switch() {
    let mut z = empty(Plan::test());
    let routes = &z.r.tracks.routes;
    let pair = routes.iter().enumerate().find_map(|(i, a)| {
        let crosses = |b: &&Route| {
            let mut all = a.all_switches();
            a.start != b.start && all.any(|s| b.all_switches().any(|o| *o == (s.0, !s.1)))
        };
        let b = routes[i + 1..].iter().find(|b| !b.shunting && crosses(b))?;
        (!a.shunting).then_some([(a.signal, a.target), (b.signal, b.target)])
    });
    let [a, b] = pair.unwrap();
    z.command(&format!("route {} {}", a.0, a.1)).unwrap();
    z.run(3.0);
    for force in ["", " 1"] {
        let e = z
            .command(&format!("route {} {}{force}", b.0, b.1))
            .unwrap_err();
        let name = z.r.section_name(a.1);
        assert!(!e.starts_with("CONFIRM") && e.contains(&name), "{e}");
    }
    assert_eq!(z.r.locks.len(), 1);
}

/// A vehicle gets into a route that is set.
#[test]
fn section_occupied_in_a_route() {
    let mut z = empty(Plan::test());
    let long = |r: &&Route| !r.shunting && r.parts.len() > 2 && !r.approach;
    let r = z.r.tracks.routes.iter().find(long).unwrap().clone();
    z.command(&format!("route {} {}", r.signal, r.target))
        .unwrap();
    z.run(3.0);
    assert!(z.r.aspects[&r.signal] != Aspect::Stop);
    let middle = z.r.sensor(r.parts[1].section).unwrap();
    z.sensor(middle, true);
    assert_eq!(z.r.aspects[&r.signal], Aspect::Stop);
    assert_eq!(z.r.locks.len(), 1, "the switches stay locked");
}

/// A route to an occupied track, where the call-on aspect needs its own confirmation.
#[test]
fn call_on_to_an_occupied_track() {
    let mut plan = Plan::test();
    let n = plan.signals.iter_mut().find(|n| n.name == "Sig-1-C");
    let call_on = Command::from((1900, true));
    n.unwrap().proceed.insert(Aspect::CallOn, call_on);
    let mut z = empty(plan);
    let signal = z.signal("Sig-1-C");
    z.sensor(29, true);
    z.route("Sig-1-C", 29, "1").unwrap();
    z.run(3.0);
    assert!(!z.clear("Sig-1-C"));
    assert!(z.command(&format!("signal {signal} 1")).is_err());
    let call = format!("signal {signal} call_on");
    let e = z.command(&call).unwrap_err();
    assert!(e.starts_with("CONFIRM") && e.contains("occupied"), "{e}");
    assert!(!z.clear("Sig-1-C"));
    z.command(&format!("{call} 1")).unwrap();
    z.run(3.0);
    assert_eq!(
        z.r.aspects[&signal],
        Aspect::CallOn,
        "nothing else clears it"
    );
    // the track has become free
    z.sensor(29, false);
    z.run(10.0);
    assert!(z.clear("Sig-1-C") && z.r.aspects[&signal] != Aspect::CallOn);
}

/// A section is given to the switch in the editor and counts at once.
#[test]
fn another_section_of_a_switch() {
    let mut plan = Plan::test();
    let (address, own) = (plan.switches[0].address, plan.switches[0].sensors.clone());
    let other = (1..=40).find(|n| !own.contains(n)).unwrap();
    let mut z = empty(plan.clone());
    z.sensor(other, true);
    z.command(&format!("switch {address} 1")).unwrap();
    plan.switches[0].sensors.push(other);
    z.r.set_plan(plan);
    let e = z.command(&format!("switch {address} 0")).unwrap_err();
    assert!(e.starts_with("OCCUPIED"), "{e}");
}

/// The command station is disconnected while a train rides.
#[test]
fn lost_command_station() {
    let mut z = Bench::settled();
    z.command("acquire 11").unwrap();
    z.run(1.0);
    z.command("speed 11 40").unwrap();
    let count = z.r.notices.len();
    let lost = Event::Disconnected("unplugged".into());
    z.r.handle_event(z.wall(), z.t, &lost);
    let told =
        z.r.notices
            .iter()
            .skip(count)
            .any(|n| n.2.contains("keep going"));
    assert!(told, "{:?}", z.r.notices);
    assert!(z.command("speed 11 60").is_err());
    // something has moved meanwhile
    z.s.trains.clear();
    z.r.handle_event(z.wall(), z.t, &Event::Connected);
    assert!(z.r.state.sensors.values().all(|s| s.occupied.is_none()));
    z.run(15.0);
    let known = (1..=40).all(|n| z.r.state.sensors[&n].occupied == Some(false));
    assert!(known, "the occupancy is read again");
    assert_eq!(z.speed(11), 0);
}

/// A train goes by every route and comes to the track that the route promises.
fn ride_all(plan: &Plan, part: usize, of: usize) -> usize {
    let mut z = Bench::on(plan.clone(), None);
    z.dt = 0.05;
    z.settle();
    let address = plan.locomotives[0].address;
    let mut rides = 0;
    for i in (part..z.r.tracks.routes.len()).step_by(of) {
        let r = z.r.tracks.routes[i].clone();
        let (Some(from), Some(to)) = (z.r.sensor(r.start), z.r.sensor(r.target)) else {
            continue;
        };
        if r.early || r.from_afar || from == to {
            continue;
        }
        z.s.trains.clear();
        z.run(6.0);
        // the train has come over the switches of its section, nobody moves them under it
        for &(number, straight) in r.all_switches() {
            let s = plan.switches.iter().find(|s| s.address == number);
            if s.unwrap().sensors.contains(&from) {
                let command = format!("switch {number} {}", u8::from(straight));
                z.command(&command).unwrap();
            }
        }
        z.run(3.0);
        z.s.place(address, Some(from));
        z.run(6.0);
        let name = format!("{from} -> {to}, signal {}", plan.signals[r.signal].name);
        let kind = if r.shunting { "shunt" } else { "route" };
        z.command(&format!("{kind} {} {}", r.signal, r.target))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        z.run(4.0);
        assert!(z.r.aspects[&r.signal] != Aspect::Stop, "{name}");
        // the alternatives may lead over other switches
        let set = z.r.locks[0].route.clone();
        assert_eq!((set.start, set.target), (r.start, r.target), "{name}");
        z.command(&format!("acquire {address}")).unwrap();
        z.run(1.0);
        let signal = &plan.signals[r.signal];
        // both ends of the return loop lead to the left, a train in it faces the upper one
        let lower = from == 40 && signal.y > 400.0;
        let forward = (z.s.faces_left(address) == signal.left) != lower;
        z.command(&format!("direction {address} {}", u8::from(forward)))
            .unwrap();
        z.command(&format!("speed {address} 50")).unwrap();
        for _ in 0..1500 {
            z.run(0.1);
            if z.s.sensors_under(address) == [to] {
                break;
            }
        }
        z.command(&format!("speed {address} 0")).unwrap();
        z.run(8.0);
        assert_eq!(z.s.sensors_under(address), [to], "{name}");
        assert!(z.r.locks.is_empty(), "{name}: {:?}", z.r.notices.back());
        assert_eq!(z.r.aspects[&r.signal], Aspect::Stop, "{name}");
        assert!(z.s.notices.is_empty(), "{name}: {:?}", z.s.notices);
        rides += 1;
    }
    rides
}

#[test]
fn a_ride_by_every_route() {
    let mut plan = Plan::test();
    // with a consent the line has to turn for each of them
    plan.arrows.push(Arrow {
        x: 700.0,
        y: 454.0,
        consent: true,
        ..Arrow::default()
    });
    let runs = [0, 1, 2, 3].map(|part| {
        let plan = plan.clone();
        std::thread::spawn(move || ride_all(&plan, part, 4))
    });
    let rides: usize = runs.into_iter().map(|r| r.join().unwrap()).sum();
    assert!(rides > 60, "{rides}");
}
