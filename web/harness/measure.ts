/** A measure's figures. Each is a line `measure <name> <value>`: the median and the worst of the samples, in milliseconds. */

const median = (values: readonly number[]): number => {
  const sorted = [...values].sort((a, b) => a - b);
  return (sorted[Math.floor((sorted.length - 1) / 2)]! + sorted[Math.ceil((sorted.length - 1) / 2)]!) / 2;
};

export const print = (name: string, values: readonly number[]): void => {
  console.log(`measure ${name}_median_ms ${median(values).toFixed(1)}`);
  console.log(`measure ${name}_max_ms ${Math.max(...values).toFixed(1)}`);
};
