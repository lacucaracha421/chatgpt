/** Single 3px anodized 4-color Cassette Datum Ribbon mounted once at the top window edge. */
export function DatumRibbon({ className }: { className?: string }) {
  return (
    <div className={className ? `ui-datum-ribbon ${className}` : "ui-datum-ribbon"} aria-hidden="true">
      <span className="ui-datum-ribbon__cream" />
      <span className="ui-datum-ribbon__ochre" />
      <span className="ui-datum-ribbon__orange" />
      <span className="ui-datum-ribbon__teal" />
    </div>
  );
}
