# NeedleDive interface design

## 1. Design direction

NeedleDive is a minimal voice assistant with independent Windows, macOS, Android and iPhone versions. The interaction details below were originally chosen for mobile. The visual identity is red and black, with a small, sharp red wireframe orb as the central interactive element. The orb resembles a robotic sphere made of visible wires. It rotates slowly at rest and moves aggressively during listening. During interpretation it takes on the appearance of a red robot eye.

Use generous empty space and keep secondary interface elements quiet. The screen should remain easy to understand even when the orb is moving. The orb itself is the microphone control. There is no separate microphone button.

## 2. Main screen layout

- **Top area** shows the NeedleDive identity with a settings gear at the top right.
- **History corner** sits beside settings at the top right and shows one recent command. Keep it compact so it does not compete with the main interaction.
- **Transcript area** appears above the orb. Show the current live transcript while listening and the final transcript during interpretation. Reserve enough room for text to wrap.
- **Orb** sits centrally in the main interaction area. Keep it small relative to the screen, with a clear touch target around the visible sphere.
- **Hints** appear only when the screen is empty. Use static example text to suggest how to speak to the assistant.
- **Results** appear as inline cards in the main content area after an action completes.

The top-right history item opens command details. The details show the command only. The exact placement of the history item and gear should be refined for narrow screens so both remain usable.

### Layout sketch

The sketch indicates relative placement. Final dimensions depend on device size and text scaling.

    NeedleDive                 Recent command  [gear]

                    Transcript

                   (red orb)

                Tap or hold to speak

## 3. Visual system

### Dark theme

Use pure black for the main background and red for the orb and prominent interactive accents. Use light text for the transcript and status labels. Keep cards and sheets distinguishable from the background with subtle surface changes or outlines.

### Light theme

Use a white background with red accents. Use dark text and adjust red tones where necessary for readable labels and controls. The orb retains its red wireframe identity.

### Theme behavior

Follow the system theme by default. Provide a manual override in settings for light or dark appearance. Define semantic colors for text, surfaces, controls, errors and status before implementation. Validate contrast in both themes.

### Typography and spacing

Use the platform system typeface as a starting point. Give the transcript more prominence than hints and secondary navigation. Keep status labels short. Use generous spacing between the header, transcript and orb. Support text wrapping and system text scaling.

## 4. Orb appearance and motion

### Shape

Build the visual concept around a small red wireframe sphere with sharp, angular lines. It should suggest a robotic eye without relying on an image of a physical eye. The wire structure should remain recognizable at rest.

### Idle

Rotate slowly. Show a concise prompt such as “Tap or hold to speak.” The orb remains the primary interaction target.

### Listening

Use aggressive movement to distinguish active capture from idle. Increase the speed and amplitude of wire movement while keeping the transcript readable. Show “Listening” and make the capture state visible without relying on animation alone.

### Interpreting

Transform the visual impression into a red robot eye. Pair it with a processing label so the user knows the captured command is being interpreted. Avoid suggesting that an action has already been performed.

### Reduced motion

Respect the device reduced-motion setting. Replace aggressive movement with a static orb and clear text indicating the current state. Keep all controls functional without animation.

## 5. Voice interaction

### Tap

1. Tap the orb to start listening when microphone permission is available.
2. Show the listening state and update the transcript above the orb.
3. Tap the orb again to stop capture and submit the speech for interpretation.

### Hold

1. Press and hold the orb to listen.
2. Show “Release to send” while the hold is active.
3. Release to stop capture and submit the speech immediately.
4. Slide away during the hold to cancel and discard the capture.

Distinguish a tap from a hold so a release does not trigger an additional tap. Make the slide-to-cancel state visible before release. Provide an accessible alternative to the slide gesture.

### Empty or incomplete speech

If there is no usable transcript, return to the idle state with a short explanation and an invitation to try again. If the request is incomplete, ask for the missing information before proposing an action.

## 6. Screen states

| State | Visible presentation | Interaction |
| --- | --- | --- |
| Idle | Slowly rotating orb and speaking prompt | Tap or hold the orb |
| Listening | Aggressive orb movement and live transcript | Tap to stop, release to send, or slide away during a hold to cancel |
| Canceling | Clear cancellation cue while sliding away | Release to discard the capture |
| Interpreting | Red robot eye, final transcript and processing label | Show progress and avoid starting another capture accidentally |
| Confirmation | Sheet with a short summary and expandable details | Confirm or cancel |
| Executing | Inline progress indication for the approved action | Show status without implying completion |
| Result | Inline result card | Read the outcome and start another command |
| Error | Inline explanation with retry when appropriate | Retry or dismiss |
| Permission denied | Explanation of microphone access and a settings link when appropriate | Open device settings or return to idle |

## 7. Confirmation sheet

When an action requires confirmation, display a native-style sheet. Start with a short plain-language summary. Offer expandable details for the action and important arguments. Keep information essential to an informed decision visible before confirmation.

Provide clear confirm and cancel controls. Dismissing the sheet cancels the pending action. If the proposal changes, present the updated details for a new confirmation. The sheet should work with large text and assistive technology.

## 8. Results and errors

Show successful actions in an inline result card with a concise outcome. A result card should describe what happened in user-facing language. Use the same area for errors, with a short explanation and a retry control when retrying makes sense.

Distinguish permission denial, incomplete speech, unsupported tasks and action failures. For denied microphone permission, explain why access is needed and offer a link to device settings when available.

## 9. History

Show one recent command in the compact top-right history area beside settings. Display command text only. Tapping it opens details containing the command only. Do not automatically execute a historical command.

Provide a history preference in settings that lets the user choose whether history persists after closing the app. The initial default remains to be decided. Define clearing behavior and explain the effect of changing the preference before implementation.

## 10. Settings

Open settings from the top-right gear. The initial settings areas are

- **Theme** for system, light and dark appearance.
- **History** for persistence preferences and clearing stored commands.
- **Accessibility** for relevant display and motion preferences, while respecting system accessibility settings.

Keep settings labels concise and show the current selection where useful.

## 11. Accessibility

- Give the orb an accessible name and expose its current listening state.
- Offer an accessible activation path that does not require holding or sliding.
- Announce meaningful state changes without reading every animation update.
- Support large text, readable contrast and generous touch targets.
- Use text alongside color and motion for status and errors.
- Ensure the confirmation sheet, settings and history details have predictable focus order.

## 12. Platform responsibilities

The shared design establishes reference screen states, interaction meanings and visual identity. Android and iPhone should use their native permission prompts, settings links, sheets and accessibility conventions. Windows and macOS each own their desktop layouts and interactions. Keep each platform's design decisions in its own UI folder.

## 13. Future design work

- Define exact orb dimensions, touch target size, spacing and color values.
- Sketch compact header behavior for long history commands and large text.
- Specify gesture thresholds and cancellation feedback through device testing.
- Review transcript wrapping and result placement with longer commands.
- Decide the default history persistence preference.
- Validate contrast, reduced motion and screen reader behavior independently on each platform.
- Review prototypes with users before finalizing animation intensity.


## 14. Desktop scope and separation

Windows and macOS each have their own UI area and should document their window layout, keyboard and pointer controls, confirmation dialogs, settings and accessibility behavior independently.

The red wireframe orb, black and white themes, and concise status labels are visual references for desktop exploration. Desktop interaction details, including how to start and stop listening with a mouse or keyboard, remain open for each version. Mobile touch gestures do not automatically apply to desktop.

- [Windows UI](windows/ui/README.md)
- [macOS UI](macos/ui/README.md)
- [Android UI](android/ui/README.md)
- [iPhone UI](ios/ui/README.md)

Keep platform-specific layouts and decisions in the corresponding folder. Update this document only for decisions intended as cross-platform design references.


## 15. App logo

The supplied NeedleDive logo is a vivid red, angular paper plane angled toward the upper right on a near-black background. It uses sharp folded facets, dark seams and a trailing scatter of red shapes.

Use the paper-plane mark as the app's brand identity. The animated wireframe orb remains the microphone interaction control. Keep the two visual roles distinct.

Each platform should plan its own app icon treatment using the supplied artwork as the reference. Review cropping, padding and legibility at small sizes for Windows, macOS, Android and iPhone. Light-theme placement and platform icon variants remain to be prepared.

Platform-specific logo assets now live with each implementation. The iOS app icon, Android launcher icon, Windows icon and macOS interface logo use the supplied artwork.
