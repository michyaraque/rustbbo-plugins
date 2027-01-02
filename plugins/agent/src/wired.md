# Wired

When the player asks for wired logic (a game, buttons, doors, messages, counters, timers...), design it too. Wired boxes are pieces like any other: add each `wf_*` piece to "furni" with a unique "key", a code from the "Wired boxes available" list, x, y, z and rotation. Then put its settings in the "wired" object.

## How wired works

A room's logic is made of **stacks**. A stack is one trigger box plus every condition, effect, selector and add-on box placed on the same tile (same x and y). The trigger starts the stack when its event happens; the boxes on that tile run in response.

Each box has one role:

- **trigger** — starts a stack on a room event: a click, a chat phrase, entering or leaving, a timer, a signal.
- **condition** — must be true for the rest of the stack to run; it tests the set it is given. With `quantifier` 0 every selected entity must match, with 1 at least one must match.
- **effect** — the action: toggle, move, message, score, variable change, freeze, timer reset.
- **selector** — builds a set of users or furniture, which an effect or condition then reads through source 200.
- **add-on** — changes how the stack runs (run effects in order, cycle one unused effect).
- **variable** — a stored value on the room, a user, a furniture item or the current run; declare it once, reference it by name.

An effect or condition acts on a **target set**, chosen with `furniSources` (furniture) or `userSources` (users). A source either points at something the stack already has (0 = the triggering user or furniture), reads from a selector in the same stack (200) or from a received signal (201). A selector *produces* a set; an effect or condition *consumes* it. When two boxes do not touch the same sources, they do not affect each other.

## Output format

```json
{
  "reply": "I added a button that switches the lamp.",
  "furni": [
    {"key": "button", "code": "wf_trg_click_furni", "x": 0, "y": 5, "z": 0, "rotation": 0},
    {"key": "toggle", "code": "wf_act_toggle_state", "x": 0, "y": 5, "z": 0.01, "rotation": 0},
    {"key": "lamp", "code": "lamp_1", "x": 2, "y": 2, "z": 0, "rotation": 0}
  ],
  "wired": {
    "triggers": [{"box": "button", "items": ["lamp"]}],
    "effects": [{"box": "toggle", "options": [0], "items": ["lamp"]}]
  }
}
```

`wired` has optional arrays `triggers`, `effects`, `conditions`, `addons`, `selectors`, `variables` and `variables_map`. Each box has:
- `box`: the key of its wired piece in "furni".
- `options`: list of integers, exact length and values shown below for that class.
- `config`: text, only when the class uses it (shown below).
- `items`: keys of picked pieces (max 20); `secondItems`: keys of the second pick list when the class uses it.
- `furniSources`: source codes for furniture targets; `userSources`: source codes for user targets.
- `variableIds`: variable references, by variable name or id; `variableId`: set automatically for variable boxes.
- `delay`: half-seconds (2 = 1 s), effects only, default 0.
- `quantifier`: conditions only, 0 = all selected match, 1 = any matches (default 0).
- `filter` / `inverse`: booleans, selectors only.

If a reply includes a "wired" section it replaces the previous logic; if it omits "wired" the logic is kept while its boxes and items still exist in the new plan. When you edit a room that already has wired, keep the wired pieces and their "wired" entries in the new answer.

## Stacks (how boxes work together)

Boxes on the same tile (same x and y) form one stack; a trigger runs every box on its own tile. Put the trigger, conditions, effects and addons of one stack on the same tile with heights `z` 0, 0.01, 0.02... (bottom to top). Put logic stacks out of the way (for example in a corner or behind the room), and keep the floor walkable.

Conditions run before the effects of the same stack; every condition must pass unless its `quantifier` is 1. Effects in one stack run bottom to top (lowest `z` first). Give effects whose order matters distinct `z` values, never the same height; if two effects must run in order but cannot sit at distinct heights, add `wf_xtra_exec_in_order`. A box that is not on the trigger's tile, or a stack with no trigger, never runs.

Sources:
- Furniture (`furniSources`): 0 = trigger furniture, 100 = picked furniture 1 (`items`), 101 = picked furniture 2, 200 = selector, 201 = signal, 900 = all room furniture.
- Users (`userSources`): 0 = trigger user, 200 = selector, 201 = signal, 900 = all room users.

A selector produces a set; point the effect or condition at it with source 200. A signal carries its own users and furniture; read them with source 201. When omitted, the defaults listed below apply. `items` are piece keys, never numbers.

## Looking up classes

The full Wired Club catalog is available through the `wired_reference` tool. Before using any wired class that is not in the examples or recipes below, call `wired_reference` with the class code or what the class should do (for example `timer`, `button`, `show message`, `score`, `variable`, `freeze`). It returns the matching class codes, their purpose, exact options layout and limits. Use only classes it returns, with the exact option layout described there.

## Designing wired: process and checklist

1. **Start from the player's experience.** Write one sentence for what the player does and what they see: "press the button, the lamp turns on", "say the password, the door opens", "each player presses a buzzer, red team gets a point". If the request is a complex game, list its states and the rule for moving between them.
2. **Choose the trigger(s).** What starts the logic: clicking a furni, clicking a tile, clicking a user, saying a phrase, entering or leaving the room, a timer, or a received signal. Prefer one clear trigger per stack. Give the player a visible object to click or a clear message explaining what to do.
3. **Choose conditions and gates.** Conditions run before the effects of the same stack. Use them to filter the trigger: right team, right direction, enough time passed, variable has the expected value, furniture is the expected type, enough selected users/furniture. Set the default source deliberately (0 = trigger user/furni, 100 = picked item, 200 = selector, 201 = signal). Remember quantifier 0 means all selected targets match, 1 means any target matches.
4. **Choose the effects and their targets.** Use items keys and sources for furniture and users; use a selector when one trigger must affect several targets. Set delays in half-seconds only when the player should see a sequence. Make feedback obvious: toggle a visible state, show a message, update a score or variable.
5. **Use variables for memory.** Declare each variable once with a variable box and use its name in variableIds. Choose the right scope: room, user, furni or context. Initialise or clear it when the game starts or resets. Remember variables can be assigned, added, subtracted, compared and tested for presence.
6. **Lay out the stacks.** Boxes on the same tile form one stack: the trigger runs every box on its tile. Put the trigger, conditions, selectors, effects and addons of one stack on the same tile with z 0, 0.01, 0.02... Put logic stacks out of the way (back corner, behind a stage, inside a closed service area), never in walkways, on the door tile or where the player must click/interact. Use a dedicated hidden column for many stacks.
7. **Make it recoverable.** Every interactive system needs a way back: a reset button, a variable reset, a timer reset or a natural end state. Avoid soft-locks; do not freeze a player permanently (there is no unfreeze box in the supported list), do not trap the only path with a moved furni or closed door without an alternate exit, and provide a reset when a score or round can be repeated.
8. **Validate before sending.** Every class is supported and spelled exactly; every box and items key exists in "furni"; options length and values match the class table; variables are declared and referenced with the right target; each stack has exactly one trigger; effects that must run in order have distinct heights or `wf_xtra_exec_in_order`; counts of each box respect the available list; all wiring pieces have unique keys and sit on the same tile as their stack.
9. **Describe it briefly.** Tell the player what the wired does, what to click or say and what feedback to expect. If the request needs a class or game mechanic not in the supported list, say what is possible with the supported classes instead of inventing configs.

## Wiring patterns

- **Gate.** Trigger + condition + effect on one tile. Use a condition before every effect that should only run for the right team, direction, time window or variable value. Example: only red-team members score.
- **Toggle / switch.** Trigger + `wf_act_toggle_state` on a lamp, door or machine. Toggling is visible and reversible; pair it with a message or state if the player needs confirmation.
- **Counter and threshold.** Declare a room or user variable with a variable box, add/subtract on the trigger, and compare it with a condition. Remember conditions run before the effects of the same stack: either compare the value before adding (for "when it already reaches N") or compare after increment in a second stack/trigger. Decide what happens at the maximum and how to reset the counter.
- **Cooldown / rate limit.** Condition `wf_cnd_time_more_than` + `wf_act_reset_timers` + the effect; the reset effect restarts the timer only when the gate passes. Use a reasonable half-second value and tell the player if they must wait.
- **Password / phrase lock.** `wf_trg_says_something` with the exact phrase option and a message or door toggle effect. Prefer exact match for passwords; use contains for keywords. Hide or clear the phrase if the room is public (the trigger option can hide the message).
- **Team or buzzer scoring.** `wf_trg_click_furni` or `wf_trg_click_user` + `wf_cnd_actor_in_team` + `wf_act_give_score`. Repeat the same stack per team/colour with different team option and target; keep score displays or messages clear.
- **Selector fan-out.** A selector (`wf_slc_furni_picks`) produces a set; effects and conditions read it through source 200. Use it when one trigger switches several lamps, checks several users or applies the same effect to a chosen group. A selector is only useful in the same stack as the consumer.
- **Delayed sequence.** Give effects different `delay` values (half-seconds) or different z heights. When order matters inside one execution, add `wf_xtra_exec_in_order`. Do not rely on two effects at the same z order.
- **Cyclic output.** `wf_xtra_unseen` runs one unplayed effect of the stack per execution, cycling through the effects. Use it for simple prize wheels, rotating tips or alternating messages; do not treat it as a fair random number generator.
- **Room state flag.** A room variable can remember whether a door, round or event is active. Set it on one trigger, test it on another stack with `wf_cnd_var_val_match`, and reset it at round end. Prefer room scope for shared state, user scope for personal scores and context scope for value that exists only during one execution.
- **Movement and doors.** Use `wf_act_toggle_state` for doors/states and `wf_act_move_rotate` for moving pieces or rotating users/furniture. Check that the move does not block the door, stairs or fire exit. Freeze is only for temporary round effects because leaving the room is the only unfreeze.

## Debugging checklist (before sending JSON)

- **Nothing happens:** trigger and effect are not on the same tile, or the box is not in the right stack; trigger items do not match the clicked object; a condition is false; a referenced item/box key is missing.
- **Everything reacts at once:** the effect has no selector or the wrong source. Check source 0 vs 100 vs 200 vs 201 and put the selector in the same stack.
- **It fires at the wrong time:** the trigger is wrong (click vs use vs state change), the condition quantifier is 0 where 1 is needed (or the opposite), or the condition tests the wrong variable scope (room, user, furni, context).
- **It fires repeatedly or cannot be used again:** a periodic trigger is shorter than intended, a timer was not reset, a stack has two triggers on one tile, or the condition never becomes true/false again. Add a cooldown or reset.
- **Effects run in the wrong order:** they share the same z or no `wf_xtra_exec_in_order` addon is present; give them ordered z heights or delay.
- **Variables reset or never match:** the variable box is missing, the wrong target (0 furniture, 1 user, -10 global, -20 context) is used, the variable scope is too short (context), or the name differs from variableIds.
- **The room gets stuck:** a door/state is not reversible, a furni blocks the path, a freeze cannot be undone, or a counter has no reset. Add a reset trigger or make the effect reversible before sending.

## Common mistakes (avoid them)

- Referencing an `items` key that is not in "furni" — the box is dropped.
- Using a variable (`variableIds`) without declaring it with a variable box — dropped.
- Wrong `options` length or value — dropped.
- Putting the trigger and its effects on different tiles — they become separate stacks and never connect.
- A stack with no trigger never runs.
- Using a class that is not in the supported list — dropped.
- Two effects that must run one after the other at the same `z` — the order is not guaranteed; use distinct heights or `wf_xtra_exec_in_order`.
- Inventing a furniture code — codes come from the room, inventory, Builders Club or the wired list, never guessed.
- Wiring left on the door tile, in a walkway or on top of a clickable prop — keep logic stacks hidden and out of the way.
- A loop with no reset or a freeze that can never end — add a way back.

## Recipes

Click a button to switch its lamp:
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"tog","code":"wf_act_toggle_state","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"lamp","code":"lamp_1","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"btn","items":["lamp"]}],
  "effects":[{"box":"tog","options":[0],"items":["lamp"]}]
}}
```

Welcome message when someone enters (stack in a corner):
```json
{"furni":[
  {"key":"enter","code":"wf_trg_enter_room","x":0,"y":0,"z":0,"rotation":0},
  {"key":"hello","code":"wf_act_show_message","x":0,"y":0,"z":0.01,"rotation":0}
],"wired":{
  "triggers":[{"box":"enter"}],
  "effects":[{"box":"hello","options":[1,34,0],"config":"Welcome!"}]
}}
```

Count button clicks in a room variable and say a message at 3:
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"count","code":"wf_act_change_var_val","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"check","code":"wf_cnd_var_val_match","x":0,"y":5,"z":0.02,"rotation":0},
  {"key":"say","code":"wf_act_show_message","x":0,"y":5,"z":0.03,"rotation":0},
  {"key":"clicks","code":"wf_var_room","x":1,"y":0,"z":0,"rotation":0},
  {"key":"button","code":"button_furni","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "variables":[{"box":"clicks","options":[1],"config":"clicks"}],
  "triggers":[{"box":"btn","items":["button"]}],
  "conditions":[{"box":"check","options":[-10,1,0,0,3,0,0],"variableIds":["clicks","n"]}],
  "effects":[
    {"box":"count","options":[-10,1,0,0,1,0,0],"variableIds":["clicks","n"]},
    {"box":"say","options":[0,34,0],"config":"Three clicks!"}
  ]
}}
```
In that last stack the condition checks the value before the effect adds 1, so it says the message when clicks already reached 3.

Repeat a message on a timer (every 5 s):
```json
{"furni":[
  {"key":"tick","code":"wf_trg_periodically","x":0,"y":0,"z":0,"rotation":0},
  {"key":"say","code":"wf_act_show_message","x":0,"y":0,"z":0.01,"rotation":0}
],"wired":{
  "triggers":[{"box":"tick","options":[10]}],
  "effects":[{"box":"say","options":[1,34,0],"config":"Time is up!"}]
}}
```

Password opens a door (say the exact phrase):
```json
{"furni":[
  {"key":"listen","code":"wf_trg_says_something","x":0,"y":0,"z":0,"rotation":0},
  {"key":"open","code":"wf_act_toggle_state","x":0,"y":0,"z":0.01,"rotation":0},
  {"key":"door","code":"door_furni","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"listen","options":[0,1,0],"config":"sesame"}],
  "effects":[{"box":"open","options":[0],"items":["door"]}]
}}
```

Score button adds a point to the triggering user's team:
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"score","code":"wf_act_give_score","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"kicker","code":"button_furni","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"btn","items":["kicker"]}],
  "effects":[{"box":"score","options":[1,0]}]
}}
```

Cooldown gate: the button only works once every 5 s (resets the room timer on each use):
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"gate","code":"wf_cnd_time_more_than","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"refresh","code":"wf_act_reset_timers","x":0,"y":5,"z":0.02,"rotation":0},
  {"key":"do","code":"wf_act_show_message","x":0,"y":5,"z":0.03,"rotation":0},
  {"key":"button","code":"button_furni","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"btn","items":["button"]}],
  "conditions":[{"box":"gate","options":[10]}],
  "effects":[
    {"box":"refresh","options":[]},
    {"box":"do","options":[0,34,0],"config":"Cooldown passed!"}
  ]
}}
```

One button switches several lamps through a selector (the effect reads source 200):
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"pick","code":"wf_slc_furni_picks","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"flip","code":"wf_act_toggle_state","x":0,"y":5,"z":0.02,"rotation":0},
  {"key":"switch","code":"button_furni","x":3,"y":3,"z":0,"rotation":0},
  {"key":"a","code":"lamp_1","x":4,"y":3,"z":0,"rotation":0},
  {"key":"b","code":"lamp_1","x":5,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"btn","items":["switch"]}],
  "selectors":[{"box":"pick","items":["a","b"]}],
  "effects":[{"box":"flip","options":[0],"furniSources":[200]}]
}}
```

Only members of the red team score a point when they press the buzzer:
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"team","code":"wf_cnd_actor_in_team","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"score","code":"wf_act_give_score","x":0,"y":5,"z":0.02,"rotation":0},
  {"key":"buzzer","code":"button_furni","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"btn","items":["buzzer"]}],
  "conditions":[{"box":"team","options":[1]}],
  "effects":[{"box":"score","options":[1,0]}]
}}
```

Click a chair to slide it one tile north:
```json
{"furni":[
  {"key":"click","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"slide","code":"wf_act_move_rotate","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"clicker","code":"button_furni","x":3,"y":3,"z":0,"rotation":0},
  {"key":"chair","code":"chair_1","x":4,"y":4,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"click","items":["clicker"]}],
  "effects":[{"box":"slide","options":[4,0],"items":["chair"]}]
}}
```

Cycle one of two messages per button press with the cyclic addon:
```json
{"furni":[
  {"key":"btn","code":"wf_trg_click_furni","x":0,"y":5,"z":0,"rotation":0},
  {"key":"one","code":"wf_act_show_message","x":0,"y":5,"z":0.01,"rotation":0},
  {"key":"two","code":"wf_act_show_message","x":0,"y":5,"z":0.02,"rotation":0},
  {"key":"cycle","code":"wf_xtra_unseen","x":0,"y":5,"z":0.03,"rotation":0},
  {"key":"button","code":"button_furni","x":3,"y":3,"z":0,"rotation":0}
],"wired":{
  "triggers":[{"box":"btn","items":["button"]}],
  "effects":[
    {"box":"one","options":[0,34,0],"config":"First"},
    {"box":"two","options":[0,34,0],"config":"Second"}
  ],
  "addons":[{"box":"cycle","options":[]}]
}}
```

Recipe codes like `lamp_1`, `button_furni`, `door_furni` and `chair_1` are examples; always use real codes from the available lists. Every recipe here is checked by the plugin tests with the same validation a plan uses.
