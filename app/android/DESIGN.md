# RadioPost for Android: interface guidelines

The app's look is concept A of the redesign of 2026-12-20, chosen by the author: quiet, exact, and
laid out for the Galaxy Tab A9+ first. It takes its colours and type from radiopost.org's design
system (`radiopost.org`, `docs/redesign/04-design-system.md`), so the app and the site read as one
product. The code is `app/src/main/java/org/radiopost/ui/Theme.kt`; the screens use only what it
defines.

## Colour

Two palettes, **Paper** (light) and **Graphite** (dark), follow the system setting. Each has a
ground, a plate (raised surfaces, text fields), a sunk tone (bands such as the radio strip), two
hairlines, three inks, one accent, and four state colours. Screens read them through `Ink`:

| Name | Use |
| --- | --- |
| `Ink.page`, `Ink.white`, `Ink.panel` | the ground, a plate, a sunk band |
| `Ink.text`, `Ink.second`, `Ink.third` | text, secondary text, labels and hints |
| `Ink.line`, `Ink.hairline` | a section's rule, a field's or button's border |
| `Ink.action` | the one primary action on a screen, links, a switch that is on |
| `Ink.good`, `Ink.warn`, `Ink.bad`, `Ink.session` | listening, caution, fault, a call in progress |

Colour carries state, never decoration. A state is also said in words (*Listening for calls*,
*In a call with N1CALL-10*), so it reads without colour. No gradients, glows, shadows for depth,
or tinted cards.

## Type

IBM Plex Sans throughout. Monospace (Plex Mono) only for what an operator reads character by
character: callsigns, frequencies, SNR, rates, the log. Sentence case everywhere, labels too.
Section titles are 19 sp; nothing on a working screen is larger, except a call's callsign.

## Shape and layout

* Corners are 2 dp. Nothing is a pill or a rounded card.
* A section is a title on a hairline (`Panel`), not a box. Sections stack with 20 dp between them.
* A button is as wide as its words (`Button`, `OutlinedButton`, `TextButton`, 40 dp tall). Only
  the in-call buttons are larger (56 dp), since they are pressed in a hurry.
* Text fields are as wide as what they hold: a callsign 150 dp, a frequency 150 dp, a grid
  square 150 dp. Text columns stop at 680 dp.
* Columns come from the width the screen has (`columnsFor`): three from 1100 dp, two from
  640 dp, else one. On the Tab A9+ landscape (1280 x 800 dp) Radio and Settings fit without
  scrolling in the common states.
* Tablets (720 dp and wider) have a navigation rail with **Write** at its top; phones have the
  bottom bar and the floating **Write** button.

## Words and honesty

The app shows only what the station, the modem, and the post office actually report. Four
things are kept apart in every place they appear: the modem (Aether, built in), the radio link
(the interface and what is heard), the gateway (a call and what it carried), and the Internet
(the post office). A message is *sent* or *delivered* only when the protocol has said so; until
then it *waits*. No screen invents a reading: an empty list says it is empty and how to fill it.

## Screenshot tests

`app/src/test/java/org/radiopost/screens/` renders the real activity with the real Rust core and
made-up sample mail, in five configurations: phone, phone dark, tablet landscape, tablet
landscape dark, and tablet portrait. The sample data never touches a real home: the tests fill
the screen models by hand and stop the radio loop from reading a station (`Live.sample`).

```
cd app/android
gradle :app:testDebugUnitTest --tests 'org.radiopost.screens.*' -Proborazzi.test.record=true   # write the pictures
gradle :app:testDebugUnitTest --tests 'org.radiopost.screens.*' -Proborazzi.test.verify=true   # fail on a change
```

The pictures go to `app/build/outputs/roborazzi/<configuration>/`. Look at them after any change
to a screen: compiling says nothing about how it looks.
