# Safeguards

Hradlo stops the trains that you drive from the panel in these cases:

- The window and all open pages do not respond for 6 s. The departure board does not count as an
  open page.
- The page from which you drive a train does not respond for 6 s. Hradlo then stops only this train.
  This occurs, for example, if the device goes to sleep.
- The connection to the command station comes back after a loss.
- You close Hradlo.
- Hradlo itself fails. It then sends a stop command to all trains before it ends.

These safeguards also apply:

- If a section is occupied, its switch moves only after you confirm this. The question stays above
  the plan for 15 s. To cancel it, press Esc or click the plan. Hradlo also shows refused commands
  there.
- If a switch has [feedback](layout-plan.md#feedback-of-switches), the signal clears only after the
  contacts confirm its position.
- Stop goes before all other commands that wait. It also ends all [rules](rules.md).
- Coupled locomotives stop together. This applies also if the command station loses one of them or a
  different throttle stops one of them.
- In automatic operation, a train stops if the sensors lose it before the end of its route. Hradlo
  then tells you which sensor to examine.
- After the start, no train moves automatically. First, confirm the saved positions. Then continue
  automatic operation.
- After the connection, Hradlo sets the signals to stop, one after the other.
- If a LocoNet command station is silent for 4 s, Hradlo sends a question. If there is no answer,
  the connection counts as lost after approximately 12 s. Hradlo then connects again.

![The question before a switch in an occupied section moves](../images/en/question.webp)
