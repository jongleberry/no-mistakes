import {
  ActionButton,
  DynamicRole,
  HiddenField,
  LabelWithLink,
  MaybeButton,
  OverwrittenRole,
  RoleButton,
  RoleImage,
  WithDefaultInput,
} from "./components";

declare const props: Record<string, unknown>;
declare const mode: string;
declare const enabled: boolean;
declare const role: string;
declare const index: number;
declare const mapName: string;
declare const url: string;
declare const active: boolean;

export const existingControls = (
  <>
    <button type="button"><a href="/items">Items</a></button>
    <a href="/outer"><button type="button">Inner</button></a>
    <button type="button"><LabelWithLink /></button>
  </>
);

export const directInteractiveTags = (
  <button type="button">
    <input />
    <input type="text" />
    <input type={null} />
    <select />
    <textarea />
    <details />
    <summary />
    <label />
    <embed />
    <iframe />
    <audio controls />
    <video controls={true} />
    <area href="/map" />
    <img useMap="#regions" />
    <object useMap="#regions" />
  </button>
);

export const directInteractiveAttrs = (
  <button type="button">
    <span role="button">Edit</span>
    <span role={"link"}>Open</span>
    <span role="checkbox">Check</span>
    <div tabIndex={0}>Focus</div>
    <div tabIndex={-1}>Focus</div>
    <div tabIndex="0">Focus</div>
    <em contentEditable>Edit</em>
    <em contentEditable="true">Edit</em>
    <em contentEditable="plaintext-only">Edit</em>
    <em contentEditable="">Edit</em>
    <a tabIndex={0}>Anchor</a>
    <svg role="button"><path d="M0 0" /></svg>
    <svg tabIndex={0}><path d="M0 0" /></svg>
  </button>
);

export const safeNonInteractive = (
  <button type="button">
    <input type="hidden" />
    <input type="HIDDEN" />
    <audio />
    <audio controls={false} />
    <video />
    <video controls={false} />
    <span role="img">Star</span>
    <span role="presentation">Text</span>
    <p role={null}>Text</p>
    <svg role="img"><path d="M0 0" /></svg>
    <div contentEditable="false">Text</div>
    <div contentEditable="inherit">Text</div>
    <div tabIndex={null}>Text</div>
    <div tabIndex={undefined}>Text</div>
    <area />
    <img alt="ok" />
    <img useMap="" />
    <span {...props}>Plain</span>
  </button>
);

export const overwrittenProps = (
  <button type="button">
    <input type="text" type="hidden" />
    <input type={mode} type="hidden" />
    <input type="hidden" type="text" />
    <audio controls controls={false} />
    <audio controls={false} controls />
    <audio {...props} controls={false}>Track</audio>
    <audio {...props} controls>Track</audio>
    <span role="button" role="img">Star</span>
    <span role="img" role="button">Edit</span>
    <span {...props} role="img">Star</span>
    <span {...props} role="button">Edit</span>
    <div tabIndex={0} tabIndex={null}>Text</div>
    <div {...props} tabIndex={0}>Focus</div>
    <div contentEditable contentEditable={false}>Text</div>
    <div {...props} contentEditable>Edit</div>
  </button>
);

export const dynamicAndTrailingSpreads = (
  <>
    <button type="button">
      <input type={mode} />
      <input type="hidden" {...props} />
      <input {...props} />
      <audio controls={enabled} />
      <audio controls {...props}>Track</audio>
      <audio controls={false} {...props}>Track</audio>
      <audio {...props}>Track</audio>
      <span role={role}>Edit</span>
      <span role="button" {...props}>Edit</span>
      <span role="img" {...props}>Star</span>
      <div tabIndex={index}>Focus</div>
      <div tabIndex={0} {...props}>Focus</div>
      <div contentEditable={enabled}>Edit</div>
      <div contentEditable {...props}>Edit</div>
      <img useMap={mapName} />
      <area href={url} />
    </button>
    <a href={url}><input /></a>
    <a href={url}><RoleButton /></a>
  </>
);

export const componentDescendants = (
  <>
    <button type="button">
      <HiddenField />
      <RoleButton />
      <RoleImage />
      <DynamicRole role={role} />
      <OverwrittenRole {...props} />
      <WithDefaultInput />
    </button>
    <ActionButton><input /></ActionButton>
    <ActionButton><span role="button">Edit</span></ActionButton>
    <ActionButton><span role="img">Star</span></ActionButton>
    <MaybeButton active={active}><input /></MaybeButton>
    <MaybeButton active={active}><span role="img">Star</span></MaybeButton>
  </>
);

export const suppressed = (
  <button type="button">
    {/* comment */}
    {
      // no-mistakes-disable-next-line react-no-nested-buttons-and-links -- intentional
      <span role="button">Edit</span>
    }
  </button>
);
