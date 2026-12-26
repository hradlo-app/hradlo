# Rules

A rule tells the layout what to do automatically. For example, a light turns on when a train comes,
a locomotive uses its horn before a tunnel, or one button moves several switches. To make a rule,
click "Add" in the tab "Rules". A rule has two parts.

![The tab Rules with two rules](../images/en/rules.webp)

**When** contains the start of the rule:

- only the button "Run" in the list
- a train enters or leaves a section
- a switch moves to the selected position
- a [model time](automatic-operation.md#departures-by-the-clock)

A rule for a section can apply to only one train. Hradlo identifies only the trains that it drives.
If something else occupies the section, the rules for "any" start. Rules for sections and switches
can apply to a part of the day, for example from 18:00 to 6:00.

**Then** contains the steps of the rule. Hradlo does them one after the other:

- turn a light on or off
- move a switch
- turn a function of a locomotive on or off
- wait
- show a notice

A function can belong to the train that started the rule.

![A rule: when a train enters the station in the evening, a light turns on and the locomotive hoots](../images/en/rule.webp)

The list shows the rules that run now. "Turn off" keeps a rule, but the rule does not start
automatically. You can still start it with its button.

## What rules cannot do

- A rule never starts a train.
- A rule moves a switch under the same conditions as the panel. If the panel would ask you, for
  example in an occupied section, the rule ends with a notice.
- If a rule moves a switch, this does not start a different rule.
- "Stop all trains" and a lost connection end all rules.
