import { useQuery } from "@tanstack/react-query"
import { FolderClock, FolderOpen } from "lucide-react"

import { FilesTable } from "@/components/files-table"
import { Button } from "@/components/ui/button"
import { Empty, ProblemNotice } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"

export function FilesPage() {
  // Files get moved and deleted outside the app, so this looks again every time.
  const files = useQuery({ ...queries.files(null), staleTime: 0, refetchOnWindowFocus: "always" })
  return (
    <Page
      title="Created files"
      description="The Excel files this app made."
      actions={
        <Button icon={FolderOpen} onClick={() => api.openOutputFolder().catch(toast.problem)}>
          Open the folder
        </Button>
      }
    >
      {files.error ? (
        <ProblemNotice error={files.error} />
      ) : (
        <FilesTable
          files={files.data}
          empty={
            <Empty icon={FolderClock} title="No files yet">
              Files show up here when you create them from a report.
            </Empty>
          }
        />
      )}
    </Page>
  )
}
