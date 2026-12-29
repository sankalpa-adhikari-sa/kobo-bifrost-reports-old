import "@/styles/app.css"

import { QueryClientProvider } from "@tanstack/react-query"
import { RouterProvider } from "@tanstack/react-router"
import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import { RunProvider } from "@/components/run"
import { ToastProvider } from "@/components/ui/toast"
import { TooltipProvider } from "@/components/ui/tooltip"
import { queryClient } from "@/lib/api"
import "@/lib/press-after-drag"
import "@/lib/theme"

import { router } from "./router"

// A file dropped beside a drop area would otherwise replace the app with the file.
for (const type of ["dragover", "drop"]) {
  addEventListener(type, (event) => {
    if ((event as DragEvent).dataTransfer?.types.includes("Files")) event.preventDefault()
  })
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <TooltipProvider delay={400}>
        <ToastProvider>
          {/* Inside the router, because its dialogs lead to other pages. */}
          <RouterProvider router={router} InnerWrap={RunProvider} />
        </ToastProvider>
      </TooltipProvider>
    </QueryClientProvider>
  </StrictMode>,
)
