using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;

public class Game : Form
{
    static string log;

    [STAThread]
    public static void Main(string[] args)
    {
        log = args[0];
        Application.Run(new Game());
    }

    static void Write(string text) { File.AppendAllText(log, text + "\r\n"); }

    Game()
    {
        Text = "Fallout76";
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        Bounds = Screen.PrimaryScreen.Bounds;
        KeyPreview = true;
        KeyDown += (s, e) => Write("key " + e.KeyCode);
        MouseDown += (s, e) => Write("click " + e.X + "," + e.Y);
        Activated += (s, e) => Write("activated");
        Deactivate += (s, e) => Write("deactivated");
    }

    protected override void OnPaintBackground(PaintEventArgs e)
    {
        using (var brush = new LinearGradientBrush(ClientRectangle, Color.SteelBlue, Color.SandyBrown, 45f))
            e.Graphics.FillRectangle(brush, ClientRectangle);
        using (var font = new Font("Arial", 40))
            for (int y = 0; y < Height; y += 90)
                e.Graphics.DrawString("stand-in game stand-in game stand-in game", font, Brushes.White, 0, y);
    }
}
