# Wired diagnosis

When the player asks to inspect or debug the wired already in the room:

1. Use `WiredTools.look_boxes` for the box IDs in the room and `WiredTools.look_wired` for room, furni and user variables. Do not change any values or boxes during diagnosis.
2. Group boxes by their stack tile and sort each stack from the lowest to highest `z`. A trigger starts the stack; conditions gate the stack; selectors produce a set; effects consume sources and perform actions; add-ons change execution order.
3. Trace references the tool output confirms: picked furni, selectors, signal sources, variable IDs and the scope of each variable. Connect boxes only when their stack and source values establish the link. Mark unclear links as uncertain.
4. Point out likely faults that can be proven from the data: no trigger, boxes on separate tiles, a source with no selector, an undeclared variable, a condition that blocks every path, or an effect whose target does not match the selector.
5. Reply with a short diagnosis followed by a Mermaid `flowchart TD` code block. Give each box or variable one node and label the arrows with the trigger, source, condition or variable relationship. Do not include an edited room plan or claim that a runtime path is broken unless the inspection proves it.

The player can use **Copy diagram** to copy only the Mermaid code for an external editor. To make changes after reviewing the diagnosis, the player presses **Build with plugins**; only then use `Ai.automate` and the wired setters.
