(() => {
  const classes = new Set(), ids = new Set();
  const nodes = document.getElementsByTagName("*");
  for (let i = 0; i < Math.min(nodes.length, 4096) && classes.size + ids.size < 1024; i++) {
    const node = nodes[i];
    if (node.id && node.id.length < 80) ids.add(node.id);
    for (const token of node.classList) {
      if (token.length < 80) classes.add(token);
      if (classes.size >= 1024) break;
    }
  }
  return JSON.stringify([[...classes], [...ids]]);
})()
