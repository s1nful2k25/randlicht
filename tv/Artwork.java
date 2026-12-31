import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.ImageIO;

class Artwork {
    public static void main(String[] args) throws Exception {
        for(boolean banner:new boolean[]{false,true}){
            int w=banner?320:144,h=banner?180:144;
            BufferedImage img=new BufferedImage(w,h,BufferedImage.TYPE_INT_RGB);
            Graphics2D g=img.createGraphics();
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_ON);
            g.setPaint(new GradientPaint(0,0,new Color(0x193243),w,h,new Color(0x0d111c)));
            g.fillRect(0,0,w,h);
            g.translate(w/2,banner?68:72);
            g.setStroke(new BasicStroke(9,BasicStroke.CAP_ROUND,BasicStroke.JOIN_ROUND));
            g.setPaint(new GradientPaint(-54,-36,new Color(0x67f5cb),54,36,new Color(0xa59afc)));
            g.drawRoundRect(-53,-33,106,66,16,16);
            g.drawPolyline(new int[]{-32,-12,1,16,32},new int[]{12,-9,4,-12,4},5);
            if(banner){
                g.setFont(new Font("SansSerif",Font.BOLD,25));
                g.setColor(Color.WHITE);
                String title="Randlicht TV";
                g.drawString(title,-g.getFontMetrics().stringWidth(title)/2,80);
            }
            g.dispose();
            ImageIO.write(img,"png",new File(args[0],banner?"banner.png":"icon.png"));
        }
    }
}
