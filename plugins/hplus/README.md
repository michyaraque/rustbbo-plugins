# HPlus

HPlus has an interface window for controlling a variety of settings and customizations. Open it from the client's toolbar icon or by typing `:hplus`.<br>
This extension was developed with AI assistance, based on the original ideas behind the HabboAirPlus project.

## Commands

### Window, pages, and client appearance

- `:hplus` — Opens the HPlus window.
- `:looks` — Opens the window directly to Wardrobe.
- `:wincolor [color]` — Changes the window colour; without a value, restores the default custom colour.
- `:headercolor [color]` — Changes the header colour; without a value, restores the default custom colour.
- `:barcolor [color]` — Changes the bottom-bar colour; without a value, restores the default custom colour.
- `:seasonal` — Turns seasonal colours on or off.
- `:infostand` — Hides or shows the client's information panel.
- `:fx [effect]` — Shows an effect on your avatar by name or number, only for you. Without a value, removes the effect.
- `:handitem [item]` — Shows an item in your avatar's hand by name or number, only for you. Without a value, removes the item.
- `:bcfloor` — Opens the floor plan editor.
- `:safetybook` — Opens the Safety book.
- `:habboway` — Opens the Habbo Way rules.
- `:calendar` — Opens the calendar.
- `:sit` — Forces your avatar to sit.
- `:stand` — Forces your avatar to stand.

### Room and furni

- `:rr` — Leaves the current room and enters it again.
- `:roomlight [brightness]` — Changes the room lighting; accepts a value from 0 to 255. Without a value, restores the original lighting.
- `:bgcolor [color]` — Changes the room background colour. Without a value, restores the original background.
- `:size [percent]` — Sets the room view size; 100 is normal and 200 is double. Without a value, restores the usual size.
- `:zoomf [percent]` — Same as `:size`: sets the room view size or restores it if no percent is given.
- `:rescam` — Centres the room again.
- `:rotate` — Plays the room rotation effect.
- `:changes` — Toggles keeping the floor and walls as they currently look or allowing them to change normally.
- `:adblock` — Hides or shows room advertisements.
- `:spawn` — Prompts for a furni name and shows that furni in your current position, only for you.
- `:cspawn` — Removes the furni you created with `:spawn`.
- `:furnimark [targets]` — Marks furni with an outline and label visible to you. Without targets, marks the selected furni; also accepts one or more IDs or technical codes. `all` marks every furni with the selected furni's technical code. Base codes also match colour variants, such as `present_wrap*8` and `present_wrap*10`; providing a specific `*n` variant matches only that colour.
- `:fmclear` — Removes marks created by `:furnimark`.
- `:furnirem [targets]` — Hides furni only for you. Uses the same target syntax as `:furnimark`, including `all` and colour variants.
- `:frclear` — Shows again the furni hidden with `:furnirem`.
- `:totem` — Starts or stops automatically using, picking up, and replacing the selected totem; each step is 500 ms apart.
- `:mpu <URL>` — Adds a custom background at your current tile in this room and reloads it. Multiple backgrounds can be added; they stay configured for this room until the client closes.
- `:mpuoffset <x> <y> <z>` — Changes the image offsets of the latest manually added background in this room and reloads it.
- `:nompu` — Removes all manually added backgrounds in this room and reloads it.
- `:mpupos <x> <y> <z>` — Repositions the latest manually added background in this room and reloads it.
- `:mpudebug` — Copies the full image URL, offsets and position of every detected `ads_background` to the clipboard, one per line.
- The Room > The view option `Show spoofed furni and MPUs` controls the fake teleports and preset backgrounds in the two supported Spanish rooms; it is on by default.

### Click actions and protections

- `:ctrl` — Toggles using furni with Ctrl and a click.
- `:shift` — Toggles not walking while Shift is held.
- `:dc` — Toggles using furni with one click.
- `:nodc` — Toggles preventing furni use with a double-click.
- `:playing` — Toggles native walk-behind-user behavior, keeps the cursor as an arrow, and prevents your avatar from turning toward users you click. This turn prevention works independently of `:turnblock`.
- `:afk` — Toggles periodic activity every 60 seconds while in a room. If you are not dancing, sends avatar expression `0`; while dancing, attempts to walk one tile beyond the room's maximum X and Y coordinates. Stops when you leave the room. `:afkdebug` toggles local action notices, off by default.
- `:walkblock` — Blocks or allows walking until you leave the room.
- `:changes` — Keeps the current room's floor and walls as they are until you leave.
- `:turnblock` — Blocks or allows your avatar to turn toward what you click.
- `:tradeblock` — Refuses all trades or allows them again.
- `:wcublock` — Toggles blocking wired click messages sent for users; `:clickuser` still works.
- `:furni` — Forces the furni chooser to open in the current room.
- `:chooser` — Opens the user chooser with wired click messages blocked while it is open.
- `:clickuser [user]` — Clicks the named user or, without a name, the selected user.
- `:clickfurni [furni]` — Clicks a furni by name, code, or ID; without a target, uses the selected furni.
- `:usefurni [furni]` — Uses a furni by name, code, or ID; without a target, uses the selected furni.
- `:movetofurni [furni]` — Walks to a furni by name, code, or ID; without a target, uses the selected furni.

### Chat

- `:say <text>` — Says the text as-is, even if it looks like a command.
- `:shout <text>` — Shouts the text as-is.
- `:whisper <text>` — Whispers the text to the selected user.
- `:chatmute` — Mutes or unmutes room chat; muted messages remain in history.
- `:fmutepets` — Mutes or unmutes pets.
- `:fmutebots` — Mutes or unmutes bots.
- `:chatcolor` — Toggles reading all messages in the same colour or keeping their original colours.
- `:typing` — Hides or shows your typing indicator to others.
- `:chatalarm [words]` — Sets words that trigger an alarm. Put each word in brackets, for example `:chatalarm [hello] [trade]`. Without words, clears the list.
- `:clearchat` — Clears the chat bubbles currently visible on screen.
- `:clearhist` — Empties chat history.
- `:pingsay` — Says the hotel's response time in the room. The bubble can use an automatic colour based on ping or your avatar's bubble.
- `:flood <text or command>` — Repeats a phrase in the room every second or repeatedly runs a command. Without text, stops the repetition.
- `:flooddelay <milliseconds>` — Changes the `:flood` interval; the minimum is 100 ms. If no value is given, prompts for one.

### Arrival alerts

Configure custom user and friend arrival alerts, including a selectable alarm sound, in Room > Room arrival alerts.
Use `:friendhl` or Room > In the room to hide or restore the client's native green friend-arrival tag.

### Wardrobe and user interactions

- `:devwar` — Opens Developer Wardrobe with the selected user's look, your last saved DevWar look, or your current look, in that order. Saving applies the chosen look and gender locally for the current client session and closes the editor; an on-screen indicator appears while it is active. The first save each session shows a warning about using unreleased or unowned clothes.
- `:stopdevwar` — Stops the local Developer Wardrobe look and restores your original look. Sending a real look change also stops DevWar.
- `:clone [user]` — Copies the look of the named or selected user; clothing you do not own is skipped.
- `:saveclone [user]` — Saves the named user's look to your wardrobe.
- `:savelook [name]` — Saves your current look under the given name; prompts for a name if omitted.
- `:uselook [name]` — Wears a saved look; prompts for a name if omitted.
- `:removelook [name]` — Removes a saved look; prompts for a name if omitted.
- `:clearlooks` — Deletes all saved looks after confirmation.
- `:figure <shared look>` — Wears a shared look by pasting its text after the command.
- `:dance <number>` — Dances using the given number, from 1 to 4; `0` stops dancing.
- `:respect [user]` — Gives respect to the named or selected user.
- `:pass [user or pet]` — Gives the item in your hand to the named or selected user, or to a pet by name.
- `:profile <account ID>` — Opens the profile for the given account ID.

### Hotkeys

- `:f1 <phrase or command>` — Assigns a phrase or command to F1; without one, clears the assignment.
- `:f2 <phrase or command>` — Assigns a phrase or command to F2; without one, clears the assignment.
- `:f3 <phrase or command>` — Assigns a phrase or command to F3; without one, clears the assignment.
- `:f4 <phrase or command>` — Assigns a phrase or command to F4; without one, clears the assignment.
- `:f5 <phrase or command>` — Assigns a phrase or command to F5; without one, clears the assignment.
- `:f6 <phrase or command>` — Assigns a phrase or command to F6; without one, clears the assignment.
- `:f7 <phrase or command>` — Assigns a phrase or command to F7; without one, clears the assignment.
- `:f8 <phrase or command>` — Assigns a phrase or command to F8; without one, clears the assignment.
- `:f9 <phrase or command>` — Assigns a phrase or command to F9; without one, clears the assignment.
- `:f10 <phrase or command>` — Assigns a phrase or command to F10; without one, clears the assignment.
- `:f11 <phrase or command>` — Assigns a phrase or command to F11; without one, clears the assignment.
- `:f12 <phrase or command>` — Assigns a phrase or command to F12; without one, clears the assignment.
- `:hkclear` — Unassigns all keys but keeps their saved phrases and commands in the interface.
- `:hkmode` — Toggles whether hotkeys run when the key is pressed or released.

### Navigator, information, and quests

- `:navfilter` — Turns the navigator filter on or off, using the lists configured in the interface.
- `:showinfo` — Toggles showing IDs, positions, rotation, and state in user, pet, and furni information.
- `:copyid` — Copies the ID of the selected user or furni.
- `:questsids` — Opens the quest viewer with quest IDs.
- `:acceptquest <number>` — Starts the quest with the given ID.
- `:tplants` — Tries to heal living monster plants in the room one at a time, with one second between attempts.
