export function RegisterSteps({ canRetry, onRegister }: { canRetry: boolean, onRegister: () => void }) {
  return (
    <div className="tco-note">
      <p>The overlay uses the account of the Text Chat mod. Link it once:</p>
      <ol className="tco-guide">
        <li>
          <b>Install the mod.</b> You need Text Chat 7.0 or later and xScal 0.7.45 or later, both from Nexus Mods.
        </li>
        <li>
          <b>Link your account.</b> Open <button type="button" className="tco-link"
            onClick={onRegister}>fo76.chat</button>, then quit the overlay with <b>Quit</b> in the setup or in the
          menu of the down arrow, and keep it closed. Start Fallout 76 and enter a world. The in-game chat shows a
          verification code. On the page agree to the rules, enter the code and select Link Discord. Stay in the game
          until you are registered.
        </li>
        <li>
          <b>Start the overlay again.</b> It finds your account by itself.
          {canRetry && ' If it does not, select Retry.'}
        </li>
      </ol>
    </div>
  )
}
