"use strict";
// The parts under the plan are resized by dragging the gaps between them. The sizes are the
// height of all of them, the width of the throttles and of the notices; 0 = the usual one,
// for the notices only one line under the others. The last one is the width of the form next
// to the plan: a timetable, a journey and the editor of the plan with its table of routes.
// The list of locomotives has the rest.
// Reading of the remembered sizes is in the head of the page.

{
  const bottom = $(".bottom"), plan = $(".workspace"), throttles = $(".throttles"), right = $(".side");
  const PLAN = 120, LIST = 400, STEP = 20;
  // a part grows at the expense of the list
  const width = part => part.offsetWidth + $(".locos").offsetWidth - LIST;
  const gaps = [
    {handle:$("#size-bottom"), part:bottom, axis:"y", sign:-1, min:60, max:() => plan.offsetHeight + bottom.offsetHeight - PLAN},
    {handle:$("#size-left"), part:throttles, axis:"x", sign:-1, min:280, max:() => width(throttles)},
    {handle:$("#size-right"), part:right, axis:"x", sign:-1, min:200, max:() => width(right), usual:usualNotices},
    {handle:$("#size-form"), get part() { return $("#routeTable").hidden ? $("#properties") : $("#routeTable"); }, axis:"x", sign:-1, min:260, max:() => Math.floor(plan.offsetWidth * .6)},
  ];

  gaps.forEach((gap, i) => {
    const {handle, axis, sign, min, max, usual} = gap;
    const size = () => axis === "y" ? gap.part.offsetHeight : gap.part.offsetWidth;
    const set = to => { sizes[i] = to && Math.round(Math.max(min, Math.min(max(), to))); applySizes(); };
    const position = e => axis === "y" ? e.clientY : e.clientX;
    let drag = null;
    handle.onpointerdown = e => {
      if (e.button) return;
      drag = {from:position(e), size:size(), moved:false};
      handle.setPointerCapture(e.pointerId);
    };
    handle.onpointermove = e => {
      if (!drag || !drag.moved && Math.abs(position(e) - drag.from) < 3) return;
      drag.moved = true;
      set(drag.size + sign * (position(e) - drag.from));
    };
    handle.onpointerup = handle.onpointercancel = () => { if (drag && drag.moved) saveSizes(); drag = null; };
    handle.ondblclick = () => { set(usual ? usual() : 0); saveSizes(); };
    handle.onkeydown = e => {
      const way = {ArrowUp:["y", -1], ArrowDown:["y", 1], ArrowLeft:["x", -1], ArrowRight:["x", 1]}[e.key];
      if (!way || way[0] !== axis) return;
      e.preventDefault();
      set(size() + sign * way[1] * STEP); saveSizes();
    };
  });
}
