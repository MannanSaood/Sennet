const stages = ['gateway', 'supervisor', 'model / tool', 'payment service', 'settlement'];

export function TransmissionTimeline() {
  return <div className="mini-timeline">
    {stages.map((label, index) => <div key={label}><span>{label}</span><i style={{ marginLeft: `${index * 7}%`, width: `${45 - index * 4}%` }} /></div>)}
  </div>;
}
