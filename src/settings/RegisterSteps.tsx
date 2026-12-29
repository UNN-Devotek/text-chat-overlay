type Props = { isDev: boolean, canRetry: boolean }

export function RegisterSteps({ isDev, canRetry }: Props) {
  return (
    <div className="tco-note">
      <p>Register once with the Text Chat mod in the game, then turn on its bridge mode:</p>
      <ol className="tco-guide">
        <li>
          <b>Install the mod.</b> You need Text Chat 7.0 or later and xScal 0.7.45 or later, both from Nexus Mods.
        </li>
        <li>
          <b>Link your account.</b> Start Fallout 76 and enter a world. The mod shows a web address and a
          verification code. Open the address in your browser and enter the code. Bridge mode must be off for this.
        </li>
        {isDev && (
          <li>
            <b>Dev build only.</b> The Dev service has its own accounts. Ask its developer to copy yours. In the
            game folder, copy Data/modsdata/textchat.json to textchat-dev.json beside it.
          </li>
        )}
        <li>
          <b>Turn on bridge mode.</b> Close the game. In the game folder, open Data/configuration/chatmod.ini with a
          text editor. Change the line bridgeMode to <code>bridgeMode = true</code>. If there is no such line, add it
          at the very top. Save the file.
        </li>
        <li>
          <b>Play.</b> Start the game and enter a world. The overlay connects by itself.
          {canRetry && ' If it does not, select Retry.'}
        </li>
      </ol>
      <p>
        In bridge mode the Text Chat mod hides its own chat window and tells the overlay your name and the players
        around you. It replaces the server bridge mod. Remove that one, because only one of them may run.
      </p>
    </div>
  )
}
