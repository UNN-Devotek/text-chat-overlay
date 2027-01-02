export function RegisterSteps({ canRetry, onRegister }: { canRetry: boolean, onRegister: () => void }) {
  return (
    <div className="tco-note">
      <p>The overlay uses the account of the Text Chat mod. Link it once:</p>
      <ol className="tco-guide">
        <li>
          <b>Install the mod.</b> You need Text Chat 7.0 or later and xScal 0.7.45 or later, both from Nexus Mods.
        </li>
        <li>
          <b>Link your account.</b> Enter a world and look for the verification code in the overlay or the
          in-game chat. Recent Text Chat builds keep the in-game chat visible during registration with
          bridge mode on. If an older build hides the in-game chat and no code appears, turn bridge mode off,
          quit the overlay, and restart Fallout 76 before entering a world.
          Open <button type="button" className="tco-link" onClick={onRegister}>fo76.chat</button>, agree to the
          rules, enter the code and select Link Discord. Stay in the game until you are registered.
        </li>
        <li>
          <b>Open the overlay.</b> Start it again if you quit it. It finds your account by itself.
          {canRetry && ' If it does not, select Retry.'}
          {' If bridge mode is on, fully close and reopen Fallout 76 after linking to hide the in-game chat.'}
        </li>
      </ol>
    </div>
  )
}
