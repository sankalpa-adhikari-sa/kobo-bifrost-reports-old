import type { LinkComponent } from "@tanstack/react-router"
import { createLink } from "@tanstack/react-router"
import type { ComponentProps } from "react"

import { Button } from "@/components/ui/button"

type Props = ComponentProps<"a"> & Pick<ComponentProps<typeof Button>, "variant" | "size" | "icon">

const Anchor = createLink(({ variant, size, icon, children, ...props }: Props) => (
  <Button variant={variant} size={size} icon={icon} nativeButton={false} role={undefined} render={<a {...props} />}>
    {children}
  </Button>
))

/** A link that looks like a button. */
export const LinkButton: LinkComponent<(props: Props) => React.ReactNode> = (props) => <Anchor {...props} />
