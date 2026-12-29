# TurboDM privacy policy

TurboDM is a download manager that runs on your computer. Its browser extension, *TurboDM
Integration*, hands the downloads you start in your browser to the TurboDM app on the same computer.

**What the extension reads.** When you download a file, the extension reads that download's
address, its file name, the page it came from, your browser's user-agent and that site's cookies.

**Video playback.** To find a video stream, the extension looks at media request URLs and
response types in the player’s frame. It keeps recent playlist and segment URLs in memory
for that page. It can ask a running TurboDM app to check available video qualities as you
play a video. If only numbered TS parts are visible, selecting the partial clip option sends
their addresses and the page title to the app.

**Where that goes.** Only to the TurboDM app on your own computer, through the browser's native
messaging. It is not sent to us or anyone else. The app sends the cookies only to the server the
file is downloaded from, as your browser would, so downloads that need you to be signed in work.

**What is stored.** The extension stores its own settings in your browser: catching on or off, a
minimum file size and the sites to leave alone. The app keeps your download list and settings on
your computer. To resume a transfer it can retain download addresses and request details,
including cookies. The local video diagnostic log records the page address without its query
string, how long the check took and the result.

**What we collect.** Nothing. There are no accounts, no analytics and no telemetry. The app contacts GitHub to
check for new releases. You can turn off *Check for updates* in the app’s options. TurboDM
also uses GitHub to fetch and update video helpers. Checking video qualities can contact
the video site and its media servers.

**Questions.** Open an issue at <https://github.com/xsobhi/turbodm/issues>.
