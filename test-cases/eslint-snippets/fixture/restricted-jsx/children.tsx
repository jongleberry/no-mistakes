import { Button, Markdown } from "@acme/ui";

export function ChildrenViolations({ text }: { text: string }) {
  return (
    <>
      <Button></Button>
      <Button />
      <Button>{/* comment */}</Button>
      <Button>

      </Button>
      <Button children={undefined} />
      <Markdown source={text}>Save</Markdown>
    </>
  );
}

export function ChildrenCleanTwins({ label }: { label: string }) {
  return (
    <>
      <Button>Save</Button>
      <Button>
        Save
      </Button>
      <Button> </Button>
      <Button>
        <span />
      </Button>
      <Button>
        <>Save</>
      </Button>
      <Button>{label}</Button>
      <Button children="Save" />
      <Button children="Save">{/* comment */}</Button>
    </>
  );
}
