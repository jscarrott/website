---
title: Author
org: STDA Sailboat Simulator
location: GitHub
repo: https://github.com/jscarrott/stda-sailboat-simulator
date: 2023 – Present
emoji: "⛵"
accent: orange
demo: sail
---
- **How do you test an autonomous sailboat without putting it in the water?** I built a simulator to see how the boat follows a route on a nautical chart before I try it on the water.
- **From the laptop to the boat** I ported a six-degree-of-freedom sailing model to Rust. I wrote the heading and sail trim controller as a no_std Rust crate. It runs on both my laptop and an nRF52840 microcontroller.
- **Testing the real controller** The simulator sends sensor readings over USB. The board runs the autopilot and sends rudder and sail commands back. I can test the hardware while the boat stays on my desk.

## CV
- Ported a six-degree-of-freedom sailboat model to Rust. Shared a no_std controller between the simulator and nRF52840 firmware, with USB hardware-in-the-loop testing using Embassy.
