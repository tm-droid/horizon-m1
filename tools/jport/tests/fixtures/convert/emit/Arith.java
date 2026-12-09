public class Arith {
    static int f(int a, int b) { int r = 0; for (int i = 0; i < a; i++) { r += i * b; if (r > 1000) r -= 7; } return r; }
    static long g(long x, long y) { return x / y + x % y + (x << 3) + (x >>> 2); }
    static double h(double d, float f) { return d * f + (int) d + (long) f; }
    public static void main(String[] args) {
        System.out.println(f(10, 3));
        System.out.println(Integer.MAX_VALUE + 1);
        System.out.println(g(-1234567890123L, 97L));
        System.out.println(h(2.5, 1.5f));
        System.out.println((int) Double.NaN + " " + (int) 1e20 + " " + (long) -1e30);
        System.out.println((byte) 200 + "," + (char) 66 + "," + (short) 70000);
        int[] a = new int[5];
        for (int i = 0; i < a.length; i++) a[i] = i * i;
        long s = 0;
        for (int v : a) s += v;
        System.out.println("sum=" + s + " " + 1.0f / 3 + " " + 10.0 / 4);
        System.out.println(Math.abs(-5) + Math.max(3, 9));
    }
}
