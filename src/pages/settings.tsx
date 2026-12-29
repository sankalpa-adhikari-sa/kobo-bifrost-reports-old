import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { getVersion } from "@tauri-apps/api/app"
import { open } from "@tauri-apps/plugin-dialog"
import { ArrowDownToLine, FolderOpen, Palette, RefreshCw, UserRound } from "lucide-react"
import { useState } from "react"

import { themes } from "@/components/app-header"
import { Button } from "@/components/ui/button"
import { Segmented } from "@/components/ui/controls"
import { Confirm, Dialog } from "@/components/ui/dialog"
import { Notice } from "@/components/ui/feedback"
import { Page, Panel, PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, problemOf, queries } from "@/lib/api"
import { setTheme, useTheme } from "@/lib/theme"
import { install, updateQuery, useInstalling } from "@/lib/updates"
import { ConnectForm } from "@/pages/connect"
import { colors, font, space } from "@/styles/tokens.stylex"

export function SettingsPage() {
  return (
    <Page narrow title="Settings" description="Your account, where files go and how the app looks.">
      <Panel title="KoboToolbox">
        <Connection />
      </Panel>
      <Panel title="Files">
        <Folder />
      </Panel>
      <Panel title="Appearance">
        <Appearance />
      </Panel>
      <Panel title="Updates">
        <Updates />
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
    onSuccess: () => client.resetQueries(),
    onError: (e) => toast.problem(e),
  })
  const connection = data?.connection
  if (!connection) return null
  return (
    <>
      <PanelRow icon={UserRound} tone="good" title={`Connected as ${connection.username}`} text={connection.server.replace("https://", "")}>
        <Button onClick={() => setAsking("token")}>Change</Button>
        <Button onClick={() => setAsking("disconnect")}>Disconnect</Button>
      </PanelRow>
      {!connection.inPasswordStore && (
        <div {...stylex.props(styles.notice)}>
          <Notice tone="warn">This computer has no password store the app can use, so your token is kept in a file only your user account can read.</Notice>
        </div>
      )}
      <Dialog open={asking === "token"} onClose={() => setAsking(null)} title="Connect again" description="With a new token, or to another account.">
        <ConnectForm server={connection.server} onDone={() => setAsking(null)} />
      </Dialog>
      <Confirm
        open={asking === "disconnect"}
        onClose={() => setAsking(null)}
        title="Disconnect from KoboToolbox?"
        description="The token and the downloaded submissions are removed from this computer. Your reports and the Excel files you created stay."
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
    const folder = await open({ directory: true, title: "Where should new Excel files go?" })
    if (!folder) return
    await api.setOutputFolder(folder)
    await client.invalidateQueries({ queryKey: queries.status.queryKey })
  }
  return (
    <>
      <PanelRow icon={FolderOpen} title="New Excel files are saved in" text={<span data-selectable>{data?.outputFolder}</span>}>
        <Button icon={FolderOpen} onClick={() => api.openOutputFolder().catch(toast.problem)}>
          Open
        </Button>
        <Button onClick={() => choose().catch(toast.problem)}>Change</Button>
      </PanelRow>
    </>
  )
}

function Appearance() {
  const theme = useTheme()
  return (
    <>
      <PanelRow icon={Palette} title="Colours">
        <Segmented
          label="Colours"
          value={theme}
          onChange={setTheme}
          options={themes}
        />
      </PanelRow>
    </>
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
      : update.error
        ? // Only an answer to the button: nobody has to know that a check in the background failed.
          asked && whyNot(problemOf(update.error).message)
        : update.isSuccess && "This is the newest version."
  return (
    <>
      <PanelRow icon={ArrowDownToLine} tone={update.data ? "good" : "idle"} title={`Kobo Excel Builder ${version.data ?? ""}`} text={text}>
        {update.data ? (
          <Button
            variant="primary"
            icon={ArrowDownToLine}
            pending={!!installing}
            onClick={() => update.data && install(update.data).catch((e) => toast.problem(e, "The update did not work"))}
          >
            {installing ? (installing.value === null ? "Downloading…" : `Downloading ${installing.value}%`) : "Update and restart"}
          </Button>
        ) : (
          <Button icon={RefreshCw} pending={update.isFetching} onClick={look}>
            Check for updates
          </Button>
        )}
      </PanelRow>
      {update.data?.body && <p {...stylex.props(styles.notes)}>{update.data.body}</p>}
    </>
  )
}

const styles = stylex.create({
  notice: { paddingInline: space[4], paddingBottom: space[4] },
  notes: { paddingInline: space[4], paddingBottom: space[4], fontSize: font.ui, whiteSpace: "pre-wrap", color: colors.mutedForeground },
})
