export function RegisterSteps({ canRetry, onRegister }: { canRetry: boolean, onRegister: () => void }) {
  return (
    <div className="tco-note">
      <p>Register once with the Text Chat mod in the game, then turn on its bridge mode:</p>
      <ol className="tco-guide">
        <li>
          <b>Install the mod.</b> You need Text Chat 7.0 or later and xScal 0.7.45 or later, both from Nexus Mods.
        </li>
        <li>
          <b>Link your account.</b> Start Fallout 76 and enter a world with bridge mode off. The in-game chat shows a
          verification code. Open <button type="button" className="tco-link" onClick={onRegister}>fo76.chat</button>,
          agree to the rules, enter the code and select Link Discord. Stay in the game until you are registered.
        </li>
        <li>
          <b>Turn on bridge mode.</b> Open the xScal plugin settings, select Text Chat and set Bridge mode to On. If
          you do not find the setting, close the game and open Data/configuration/chatmod.ini in the game folder with
          a text editor. Change the line bridgeMode to <code>bridgeMode = true</code>, or add it at the very top if
          it is missing. Save the file.
        </li>
        <li>
          <b>Play.</b> Restart the game and enter a world. The overlay connects by itself.
          {canRetry && ' If it does not, select Retry.'}
        </li>
      </ol>
      <p>
        <b>While bridge mode is on, the in-game chat window of the Text Chat mod is disabled.</b> You chat in the
        overlay instead. Turn bridge mode off to get the in-game window back.
      </p>
      <p>
        Bridge mode tells the overlay your name and the players around you. It replaces the server bridge mod.
        Remove that one, because only one of them may run.
      </p>
    </div>
  )
}
