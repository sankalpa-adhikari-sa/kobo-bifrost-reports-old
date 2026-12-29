import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { getVersion } from "@tauri-apps/api/app"
import { open } from "@tauri-apps/plugin-dialog"
import { ArrowDownToLine, FolderOpen, FolderPen, KeyRound, LockOpen, Palette, RefreshCw, Unplug, UserRound } from "lucide-react"
import { useState } from "react"

import { themes } from "@/components/app-header"
import { BackgroundSwitch } from "@/components/background-switch"
import { BackupRows } from "@/components/backup"
import { ClaudeRows } from "@/components/claude"
import { CountryRow } from "@/components/country"
import { Button } from "@/components/ui/button"
import { Segmented } from "@/components/ui/controls"
import { Confirm, Dialog } from "@/components/ui/dialog"
import { Page, Panel, PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, problemOf, queries } from "@/lib/api"
import { setTheme, useTheme } from "@/lib/theme"
import { install, readAllAgain, updateQuery, useInstalling } from "@/lib/updates"
import { ConnectForm } from "@/pages/connect"
import { colors, font, space } from "@/styles/tokens.stylex"

export function SettingsPage() {
  return (
    <Page title="Settings" description="Your account, where files go and how the app looks.">
      <Panel title="Your KoboToolbox account">
        <Connection />
      </Panel>
      <Panel title="This app">
        <Folder />
        <BackgroundSwitch />
        <CountryRow />
        <Appearance />
        <Updates />
      </Panel>
      <Panel title="Help from Claude" about="Only when you ask for it.">
        <ClaudeRows />
      </Panel>
      <Panel title="Backup">
        <BackupRows />
      </Panel>
    </Page>
  )
}

function Connection() {
  const client = useQueryClient()
  const { data } = useQuery(queries.status)
  const [asking, setAsking] = useState<"token" | "disconnect" | null>(null)
  const disconnect = useMutation({
    mutationFn: api.disconnect,
    onSuccess: () => readAllAgain(client),
    onError: (e) => toast.problem(e),
  })
  const connection = data?.connection
  if (!connection) return null
  return (
    <>
      <PanelRow icon={UserRound} tone="good" title={`Connected as ${connection.username}`} text={connection.server.replace("https://", "")}>
        <Button size="sm" icon={KeyRound} onClick={() => setAsking("token")}>
          Change account or token
        </Button>
        <Button size="sm" icon={Unplug} onClick={() => setAsking("disconnect")}>
          Disconnect
        </Button>
      </PanelRow>
      {!connection.inPasswordStore && (
        <PanelRow icon={LockOpen} tone="warn" title="Your token is kept in a file" text="This computer has no password store the app can use. Only your user account can read the file." />
      )}
      <Dialog wide open={asking === "token"} onClose={() => setAsking(null)} title="Connect again" description="With a new token, or to another account. Another account removes the downloaded submissions, your corrections and what you wrote for documents from this computer.">
        <ConnectForm server={connection.server} onDone={() => setAsking(null)} />
      </Dialog>
      <Confirm
        open={asking === "disconnect"}
        onClose={() => setAsking(null)}
        title="Disconnect from KoboToolbox?"
        description="The token, the downloaded submissions, your corrections and what you wrote for documents are removed from this computer. Your reports and the files you created stay. To keep the rest, save a backup first."
        action="Disconnect"
        pending={disconnect.isPending}
        onConfirm={() => disconnect.mutate()}
      />
    </>
  )
}

function Folder() {
  const client = useQueryClient()
  const { data } = useQuery(queries.status)
  const choose = async () => {
    const folder = await open({ directory: true, title: "Where should new files go?" })
    if (!folder) return
    await api.setOutputFolder(folder)
    await client.invalidateQueries({ queryKey: queries.status.queryKey })
  }
  return (
    <PanelRow icon={FolderOpen} title="Folder for new files" text={<span data-selectable>{data?.outputFolder}</span>}>
      <Button size="sm" icon={FolderOpen} onClick={() => api.openOutputFolder().catch(toast.problem)}>
        Open
      </Button>
      <Button size="sm" icon={FolderPen} onClick={() => choose().catch(toast.problem)}>
        Choose another
      </Button>
    </PanelRow>
  )
}

function Appearance() {
  const theme = useTheme()
  return (
    <PanelRow icon={Palette} title="Colours" text="Light, dark, or the same as your computer.">
      <Segmented label="Colours" value={theme} onChange={setTheme} options={themes} />
    </PanelRow>
  )
}

/** Only a release knows where to look for the next one (.github/workflows/release.yml). */
const whyNot = (message: string) =>
  message.includes("endpoints")
    ? "This copy was not made by a release, so it cannot update itself."
    : "The app could not look for a new version. Check your internet connection and try again."

function Updates() {
  const version = useQuery({ queryKey: ["version"], queryFn: getVersion })
  const update = useQuery(updateQuery)
  const installing = useInstalling()
  const [asked, setAsked] = useState(false)
  const look = () => {
    setAsked(true)
    void update.refetch()
  }
  const text = update.data
    ? `Version ${update.data.version} is available.`
    : update.isFetching
      ? "Looking for a new version…"
      : update.error && asked
        ? // Only an answer to the button: nobody has to know that a check in the background failed.
          whyNot(problemOf(update.error).message)
        : update.isSuccess
          ? "This is the newest version."
          : "New versions are offered here and in the sidebar."
  return (
    <>
      <PanelRow icon={ArrowDownToLine} tone={update.data ? "good" : "idle"} title={`Kobo Excel Builder ${version.data ?? ""}`} text={text}>
        {update.data ? (
          <Button
            variant="primary"
            size="sm"
            icon={ArrowDownToLine}
            pending={!!installing}
            onClick={() => update.data && install(update.data).catch((e) => toast.problem(e, "The update did not work"))}
          >
            {installing ? (installing.value === null ? "Downloading…" : `Downloading ${installing.value}%`) : "Update and restart"}
          </Button>
        ) : (
          <Button size="sm" icon={RefreshCw} pending={update.isFetching} onClick={look}>
            Check for updates
          </Button>
        )}
      </PanelRow>
      {update.data?.body && <p {...stylex.props(styles.notes)}>{update.data.body}</p>}
    </>
  )
}

const styles = stylex.create({
  // Under the text of its row, past the tile.
  notes: { paddingInlineStart: 68, paddingInlineEnd: space[4], paddingBottom: space[4], fontSize: font.ui, whiteSpace: "pre-wrap", color: colors.mutedForeground },
})
